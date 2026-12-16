//! The password lives in the OS keystore, never in the synced document, and
//! never in a file: without a keystore it is not kept at all.

use anyhow::Result;

use crate::error::{ErrorCode, fail};
use crate::secrets::SecretStore;

fn account(device_id: &str) -> String {
    format!("{device_id}.untis")
}

fn keystore(secrets: Option<&dyn SecretStore>) -> Result<&dyn SecretStore> {
    secrets.ok_or_else(|| {
        fail(
            ErrorCode::KeystoreUnavailable,
            "the WebUntis password is only kept in the OS keystore, which is turned off",
        )
    })
}

pub fn store_password(
    secrets: Option<&dyn SecretStore>,
    device_id: &str,
    password: &str,
) -> Result<()> {
    keystore(secrets)?.set(&account(device_id), password.as_bytes())
}

/// `None` if there is none (or it was forgotten).
pub fn load_password(secrets: Option<&dyn SecretStore>, device_id: &str) -> Result<Option<String>> {
    let secret = keystore(secrets)?.get(&account(device_id))?;
    Ok(secret
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(&s).into_owned()))
}

/// The keystore has no delete, so the secret is emptied.
pub fn forget_password(secrets: Option<&dyn SecretStore>, device_id: &str) -> Result<()> {
    keystore(secrets)?.set(&account(device_id), b"")
}
