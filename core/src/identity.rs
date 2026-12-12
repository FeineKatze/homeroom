//! Device identity: a keypair plus a self-signed certificate.

use std::{fmt, path::Path};

use anyhow::{Context, Result, anyhow};
use data_encoding::{BASE32_NOPAD, HEXLOWER_PERMISSIVE};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use sha2::{Digest, Sha256};

use crate::{
    error::{ErrorCode, coded, fail},
    secrets::SecretStore,
    store::write_private,
};

/// SHA-256 of a certificate in DER form. This is what peers pin.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fingerprint(pub [u8; 32]);

impl Fingerprint {
    pub fn of_cert(der: &[u8]) -> Self {
        Self(Sha256::digest(der).into())
    }

    pub fn to_hex(self) -> String {
        HEXLOWER_PERMISSIVE.encode(&self.0)
    }

    pub fn from_hex(s: &str) -> Result<Self> {
        let bytes = HEXLOWER_PERMISSIVE.decode(s.as_bytes())?;
        let arr = bytes
            .try_into()
            .map_err(|_| anyhow!("fingerprint must be 32 bytes"))?;
        Ok(Self(arr))
    }
}

impl fmt::Debug for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", &self.to_hex()[..16])
    }
}

/// Short device ID: hash of the certificate's public key.
pub fn device_id_of_cert(der: &[u8]) -> Result<String> {
    let (_, cert) = x509_parser::parse_x509_certificate(der)
        .map_err(|e| anyhow!("invalid certificate: {e}"))?;
    let hash = Sha256::digest(cert.public_key().raw);
    Ok(BASE32_NOPAD.encode(&hash[..10]).to_ascii_lowercase())
}

pub struct Identity {
    pub device_id: String,
    pub fingerprint: Fingerprint,
    cert_der: Vec<u8>,
    key_der: Vec<u8>,
}

impl Identity {
    pub fn generate() -> Result<Self> {
        let generated = rcgen::generate_simple_self_signed(vec!["schoolsync.local".to_string()])?;
        Self::from_parts(
            generated.cert.der().to_vec(),
            generated.signing_key.serialize_der(),
        )
    }

    pub(crate) fn from_parts(cert_der: Vec<u8>, key_der: Vec<u8>) -> Result<Self> {
        Ok(Self {
            device_id: device_id_of_cert(&cert_der)?,
            fingerprint: Fingerprint::of_cert(&cert_der),
            cert_der,
            key_der,
        })
    }

    /// Load the identity from `dir`, creating it on first run. The certificate
    /// is always a file; the private key goes to `secrets` if possible, and to
    /// a file otherwise. Also returns a description of where the key is.
    ///
    /// The caller must hold the store lock.
    pub(crate) fn load_or_create(
        dir: &Path,
        secrets: Option<&dyn SecretStore>,
    ) -> Result<(Self, String)> {
        let cert_path = dir.join("cert.der");
        let key_path = dir.join("key.der");
        match (cert_path.exists(), key_path.exists()) {
            (true, true) => {
                let id = Self::from_parts(
                    std::fs::read(&cert_path).context("reading cert.der")?,
                    std::fs::read(&key_path).context("reading key.der")?,
                )?;
                // An identity from before the keystore was used, or one that
                // had to fall back to a file.
                let location = id.hand_over_key(&key_path, secrets)?;
                Ok((id, location))
            }
            (true, false) => {
                let cert = std::fs::read(&cert_path).context("reading cert.der")?;
                let account = device_id_of_cert(&cert)?;
                let Some(secrets) = secrets else {
                    return Err(fail(
                        ErrorCode::KeyMissing,
                        format!(
                            "the private key of {account} is in the OS keystore, which is turned off"
                        ),
                    ));
                };
                // Never make a new identity here: that would break every
                // pairing, for what may only be a locked keystore.
                let key = secrets
                    .get(&account)
                    .with_context(|| {
                        coded(
                            ErrorCode::KeystoreUnavailable,
                            format!("cannot read the private key; unlock the {}", secrets.name()),
                        )
                    })?
                    .ok_or_else(|| {
                        fail(
                            ErrorCode::KeyMissing,
                            format!("the {} has no key for {account}", secrets.name()),
                        )
                    })?;
                Ok((Self::from_parts(cert, key)?, secrets.name().to_string()))
            }
            (false, true) => Err(fail(
                ErrorCode::DataDamaged,
                format!(
                    "incomplete identity in {}: key.der without cert.der",
                    dir.display()
                ),
            )),
            (false, false) => {
                let id = Self::generate()?;
                write_private(&key_path, &id.key_der)?;
                write_private(&cert_path, &id.cert_der)?;
                let location = id.hand_over_key(&key_path, secrets)?;
                Ok((id, location))
            }
        }
    }

    /// Move the key from its file into the keystore. The file is only deleted
    /// once the key has been read back intact.
    fn hand_over_key(&self, key_path: &Path, secrets: Option<&dyn SecretStore>) -> Result<String> {
        let Some(secrets) = secrets else {
            return Ok("file".into());
        };
        let stored = secrets
            .set(&self.device_id, &self.key_der)
            .and_then(|()| secrets.get(&self.device_id));
        match stored {
            Ok(Some(key)) if key == self.key_der => {
                std::fs::remove_file(key_path).context("removing key.der")?;
                Ok(secrets.name().to_string())
            }
            Ok(_) => Ok(format!("file ({} did not return the key)", secrets.name())),
            Err(e) => Ok(format!("file ({e:#})")),
        }
    }

    /// ECDSA signature with the identity key.
    pub(crate) fn sign(&self, message: &[u8]) -> Result<Vec<u8>> {
        use ring::signature::{
            ECDSA_P256_SHA256_ASN1_SIGNING, ECDSA_P384_SHA384_ASN1_SIGNING, EcdsaKeyPair,
        };
        let rng = ring::rand::SystemRandom::new();
        // Which curve depends on the rcgen version that created the identity.
        let key = EcdsaKeyPair::from_pkcs8(&ECDSA_P384_SHA384_ASN1_SIGNING, &self.key_der, &rng)
            .or_else(|_| {
                EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &self.key_der, &rng)
            })
            .map_err(|e| anyhow!("identity key: {e}"))?;
        let signature = key
            .sign(&rng, message)
            .map_err(|_| anyhow!("signing failed"))?;
        Ok(signature.as_ref().to_vec())
    }

    pub fn cert(&self) -> CertificateDer<'static> {
        CertificateDer::from(self.cert_der.clone())
    }

    pub fn key(&self) -> PrivateKeyDer<'static> {
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key_der.clone()))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;
    use crate::secrets::MemoryStore;

    #[test]
    fn a_new_key_goes_to_the_keystore() {
        let dir = tempfile::TempDir::new().unwrap();
        let store = MemoryStore::default();
        let (first, location) = Identity::load_or_create(dir.path(), Some(&store)).unwrap();
        assert_eq!(location, "test keystore");
        assert!(!dir.path().join("key.der").exists());
        let (again, _) = Identity::load_or_create(dir.path(), Some(&store)).unwrap();
        assert_eq!(first.device_id, again.device_id);
        again.sign(b"the key still works").unwrap();
    }

    #[test]
    fn an_existing_key_file_is_migrated_without_changing_identity() {
        let dir = tempfile::TempDir::new().unwrap();
        let (old, _) = Identity::load_or_create(dir.path(), None).unwrap();
        assert!(dir.path().join("key.der").exists());
        let store = MemoryStore::default();
        let (new, _) = Identity::load_or_create(dir.path(), Some(&store)).unwrap();
        assert_eq!(old.fingerprint, new.fingerprint);
        assert!(!dir.path().join("key.der").exists());
        assert_eq!(store.secrets.lock().unwrap()[&new.device_id], old.key_der);
    }

    #[test]
    fn a_broken_keystore_keeps_the_file() {
        let dir = tempfile::TempDir::new().unwrap();
        let store = MemoryStore::default();
        store.broken.store(true, Ordering::Relaxed);
        let (_, location) = Identity::load_or_create(dir.path(), Some(&store)).unwrap();
        assert!(location.starts_with("file ("), "{location}");
        assert!(dir.path().join("key.der").exists());
    }

    #[test]
    fn a_locked_keystore_never_replaces_the_identity() {
        let dir = tempfile::TempDir::new().unwrap();
        let store = MemoryStore::default();
        Identity::load_or_create(dir.path(), Some(&store)).unwrap();
        let cert = std::fs::read(dir.path().join("cert.der")).unwrap();

        store.broken.store(true, Ordering::Relaxed);
        assert!(Identity::load_or_create(dir.path(), Some(&store)).is_err());
        store.broken.store(false, Ordering::Relaxed);
        store.secrets.lock().unwrap().clear();
        assert!(Identity::load_or_create(dir.path(), Some(&store)).is_err());
        assert!(Identity::load_or_create(dir.path(), None).is_err());

        assert_eq!(std::fs::read(dir.path().join("cert.der")).unwrap(), cert);
    }
}
