//! Encryption of the document at rest (ChaCha20-Poly1305).
//!
//! The key is random, one per device, and lives in the OS keystore. Without a
//! usable keystore it goes into a file next to the data, which protects little.
//!
//! Only the document is encrypted. Settings, peers and revocations are not.

use std::path::Path;

use anyhow::{Context, Result, anyhow, bail};
use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};

use crate::error::{ErrorCode, coded, fail};
use crate::{secrets::SecretStore, store::write_private};

/// Starts every encrypted file. Automerge data starts differently.
const MAGIC: &[u8] = b"SSENC1";
const KEY_FILE: &str = "data.key";
const KEY_LEN: usize = 32;

pub(crate) struct Vault {
    key: LessSafeKey,
    /// Ties a file to this device's key.
    aad: Vec<u8>,
    /// Where the key is, for display.
    pub location: String,
    /// The key is in a file rather than a keystore.
    pub in_file: bool,
}

pub(crate) fn is_encrypted(data: &[u8]) -> bool {
    data.starts_with(MAGIC)
}

impl Vault {
    /// Find or create the data key. `have_encrypted` says whether there is
    /// already data that only the existing key can read: then a new key is
    /// never made.
    ///
    /// The caller must hold the store lock.
    pub fn open(
        dir: &Path,
        device_id: &str,
        secrets: Option<&dyn SecretStore>,
        have_encrypted: bool,
    ) -> Result<Self> {
        let account = format!("{device_id}.data");
        let file = dir.join(KEY_FILE);
        if file.exists() {
            let key = std::fs::read(&file).context("reading data.key")?;
            // The keystore may be usable now, though it was not before.
            let moved = secrets.map(|s| hand_over(s, &account, &key));
            return match moved {
                Some(Ok(name)) => {
                    std::fs::remove_file(&file).context("removing data.key")?;
                    Self::new(&key, device_id, name, false)
                }
                Some(Err(e)) => Self::new(&key, device_id, format!("file ({e:#})"), true),
                None => Self::new(&key, device_id, "file".into(), true),
            };
        }

        let mut reason = None;
        if let Some(secrets) = secrets {
            match secrets.get(&account) {
                Ok(Some(key)) => {
                    return Self::new(&key, device_id, secrets.name().into(), false);
                }
                Ok(None) if have_encrypted => {
                    return Err(fail(
                        ErrorCode::KeyMissing,
                        format!(
                            "the data is encrypted, but the {} has no key for it",
                            secrets.name()
                        ),
                    ));
                }
                Err(e) if have_encrypted => {
                    return Err(e).with_context(|| {
                        coded(
                            ErrorCode::KeystoreUnavailable,
                            format!("cannot read the data key; unlock the {}", secrets.name()),
                        )
                    });
                }
                Ok(None) => {}
                Err(e) => reason = Some(format!("{e:#}")),
            }
        } else if have_encrypted {
            return Err(fail(
                ErrorCode::KeyMissing,
                "the data is encrypted, but its key is in the OS keystore, which is turned off",
            ));
        }

        let mut key = [0u8; KEY_LEN];
        getrandom::fill(&mut key).map_err(|e| anyhow!("random: {e}"))?;
        if let (Some(secrets), None) = (secrets, &reason) {
            match hand_over(secrets, &account, &key) {
                Ok(name) => return Self::new(&key, device_id, name, false),
                Err(e) => reason = Some(format!("{e:#}")),
            }
        }
        write_private(&file, &key)?;
        let location = reason.map_or_else(|| "file".into(), |r| format!("file ({r})"));
        Self::new(&key, device_id, location, true)
    }

    fn new(key: &[u8], device_id: &str, location: String, in_file: bool) -> Result<Self> {
        let key = UnboundKey::new(&CHACHA20_POLY1305, key)
            .map_err(|_| anyhow!("the data key has the wrong length"))?;
        Ok(Self {
            key: LessSafeKey::new(key),
            aad: [MAGIC, device_id.as_bytes()].concat(),
            location,
            in_file,
        })
    }

    pub fn seal(&self, plain: &[u8]) -> Result<Vec<u8>> {
        // Random nonces are safe for far more saves than a device will make.
        let mut nonce = [0u8; NONCE_LEN];
        getrandom::fill(&mut nonce).map_err(|e| anyhow!("random: {e}"))?;
        let mut body = plain.to_vec();
        self.key
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(&self.aad),
                &mut body,
            )
            .map_err(|_| anyhow!("encryption failed"))?;
        Ok([MAGIC, &nonce, &body].concat())
    }

    pub fn open_sealed(&self, sealed: &[u8]) -> Result<Vec<u8>> {
        let damaged = || {
            fail(
                ErrorCode::DataDamaged,
                "cannot decrypt the data: damaged, or written with another key",
            )
        };
        let rest = sealed.strip_prefix(MAGIC).ok_or_else(damaged)?;
        let (nonce, body) = rest.split_at_checked(NONCE_LEN).ok_or_else(damaged)?;
        let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| damaged())?;
        let mut body = body.to_vec();
        let plain_len = self
            .key
            .open_in_place(nonce, Aad::from(&self.aad), &mut body)
            .map_err(|_| damaged())?
            .len();
        body.truncate(plain_len);
        Ok(body)
    }
}

/// Put the key into the keystore and check that it comes back intact.
fn hand_over(secrets: &dyn SecretStore, account: &str, key: &[u8]) -> Result<String> {
    secrets.set(account, key)?;
    if secrets.get(account)?.as_deref() != Some(key) {
        bail!("{} did not return the key", secrets.name());
    }
    Ok(secrets.name().into())
}
