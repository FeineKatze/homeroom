//! Device identity: a keypair plus a self-signed certificate.

use std::{fmt, path::Path};

use anyhow::{Context, Result, anyhow};
use data_encoding::{BASE32_NOPAD, HEXLOWER_PERMISSIVE};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use sha2::{Digest, Sha256};

use crate::store::write_private;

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

    /// Load the identity from `dir`, creating it on first run.
    /// The caller must hold the store lock.
    pub(crate) fn load_or_create(dir: &Path) -> Result<Self> {
        let cert_path = dir.join("cert.der");
        let key_path = dir.join("key.der");
        match (cert_path.exists(), key_path.exists()) {
            (true, true) => Self::from_parts(
                std::fs::read(&cert_path).context("reading cert.der")?,
                std::fs::read(&key_path).context("reading key.der")?,
            ),
            // A certificate without a key (or the reverse) means something is
            // wrong. Silently regenerating would break every pairing.
            (true, false) | (false, true) => Err(anyhow!(
                "incomplete identity in {}: need both cert.der and key.der",
                dir.display()
            )),
            (false, false) => {
                let id = Self::generate()?;
                write_private(&key_path, &id.key_der)?;
                write_private(&cert_path, &id.cert_der)?;
                Ok(id)
            }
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
