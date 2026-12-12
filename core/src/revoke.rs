//! Signed revocations, shared through the document.
//!
//! Any device that can write to the document (that is, any paired device) may
//! revoke any other, and a revocation is permanent. The signature records who
//! did it and stops an entry from being altered; it is not an extra permission
//! check, because there is no owner device.

use anyhow::{Result, anyhow};
use data_encoding::HEXLOWER_PERMISSIVE as HEX;
use ring::signature::{ECDSA_P256_SHA256_ASN1, ECDSA_P384_SHA384_ASN1, UnparsedPublicKey};
use serde::{Deserialize, Serialize};

use crate::identity::{Fingerprint, Identity, device_id_of_cert};

/// A device that is refused everywhere.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RevokedDevice {
    /// The device ID, or the certificate fingerprint if the ID is not known.
    pub id: String,
    pub name: Option<String>,
    /// Unix milliseconds.
    pub revoked_at: Option<u64>,
    /// ID of the device that revoked it.
    pub revoked_by: Option<String>,
    pub this_device: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Revocation {
    /// Certificate fingerprint of the revoked device, hex.
    pub target: String,
    /// Unix milliseconds.
    pub revoked_at: u64,
    /// The revoker's certificate, hex DER.
    signer_cert: String,
    signature: String,
    /// The revoked device's ID and name, so that devices which never met it
    /// can show something. Not signed: for display only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

fn message(target: Fingerprint, signer: Fingerprint, revoked_at: u64) -> Vec<u8> {
    let mut m = b"schoolsync revoke v1".to_vec();
    m.extend_from_slice(&target.0);
    m.extend_from_slice(&signer.0);
    m.extend_from_slice(&revoked_at.to_be_bytes());
    m
}

impl Revocation {
    pub fn sign(signer: &Identity, target: Fingerprint, revoked_at: u64) -> Result<Self> {
        let signature = signer.sign(&message(target, signer.fingerprint, revoked_at))?;
        Ok(Self {
            target: target.to_hex(),
            revoked_at,
            signer_cert: HEX.encode(&signer.cert()),
            signature: HEX.encode(&signature),
            id: None,
            name: None,
        })
    }

    /// Check the signature. Returns the revoked fingerprint and the signer's
    /// device ID.
    pub fn verify(&self) -> Result<(Fingerprint, String)> {
        let target = Fingerprint::from_hex(&self.target)?;
        let cert = HEX.decode(self.signer_cert.as_bytes())?;
        let signature = HEX.decode(self.signature.as_bytes())?;
        let (_, parsed) = x509_parser::parse_x509_certificate(&cert)
            .map_err(|e| anyhow!("invalid signer certificate: {e}"))?;
        let key = &parsed.public_key().subject_public_key.data;
        // An uncompressed P-384 point is 97 bytes.
        let algorithm = if key.len() == 97 {
            &ECDSA_P384_SHA384_ASN1
        } else {
            &ECDSA_P256_SHA256_ASN1
        };
        UnparsedPublicKey::new(algorithm, key)
            .verify(
                &message(target, Fingerprint::of_cert(&cert), self.revoked_at),
                &signature,
            )
            .map_err(|_| anyhow!("bad revocation signature"))?;
        Ok((target, device_id_of_cert(&cert)?))
    }

    /// Document key. One per target and signer, so that two devices revoking
    /// the same one do not conflict.
    pub(crate) fn key_suffix(&self) -> Result<String> {
        let (_, signer) = self.verify()?;
        Ok(format!("{}:{signer}", self.target))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn works_with_p256_identities_too() {
        let generated = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
        let cert = rcgen::CertificateParams::new(vec!["schoolsync.local".to_string()])
            .unwrap()
            .self_signed(&generated)
            .unwrap();
        let signer = Identity::from_parts(cert.der().to_vec(), generated.serialize_der()).unwrap();
        let entry = Revocation::sign(&signer, Fingerprint([5; 32]), 1).unwrap();
        entry.verify().unwrap();
    }

    #[test]
    fn signature_covers_target_time_and_signer() {
        let signer = Identity::generate().unwrap();
        let target = Fingerprint([3; 32]);
        let good = Revocation::sign(&signer, target, 1000).unwrap();
        assert_eq!(good.verify().unwrap(), (target, signer.device_id.clone()));

        let mut other_target = good.clone();
        other_target.target = Fingerprint([4; 32]).to_hex();
        let mut other_time = good.clone();
        other_time.revoked_at += 1;
        let mut other_signer = good.clone();
        other_signer.signer_cert = HEX.encode(&Identity::generate().unwrap().cert());
        for forged in [other_target, other_time, other_signer] {
            assert!(forged.verify().is_err());
        }
    }
}
