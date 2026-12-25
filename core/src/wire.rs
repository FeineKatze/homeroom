//! Framing: `u32 length (big endian) | u8 kind | payload`.

use std::net::IpAddr;

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// Generous for a task list, small enough to bound memory use.
const MAX_FRAME: usize = 16 * 1024 * 1024;

const KIND_HELLO: u8 = 0;
const KIND_SYNC: u8 = 1;
const KIND_PAIRING: u8 = 2;
/// The WebUntis login and the answer to it, on a connection of their own.
const KIND_UNTIS: u8 = 3;
/// A revocation and the receipt for it, on a connection of their own.
const KIND_REVOKED: u8 = 4;

/// What a device tells a peer about itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub name: String,
    /// Port it listens on.
    pub port: u16,
    /// Current interface addresses.
    pub addresses: Vec<IpAddr>,
    /// Newest document layout it understands. Builds that predate the field
    /// understand 1.
    #[serde(default = "first_schema")]
    pub schema_version: u32,
}

fn first_schema() -> u32 {
    1
}

pub(crate) enum Message {
    /// First message in both directions on a sync connection, and sent again
    /// whenever the contents change.
    Hello(DeviceInfo),
    /// An Automerge sync protocol message.
    Sync(Vec<u8>),
}

async fn write_frame(w: &mut (impl AsyncWrite + Unpin), kind: u8, payload: &[u8]) -> Result<()> {
    let len = payload.len() + 1;
    if len > MAX_FRAME {
        bail!("frame too large: {len} bytes");
    }
    w.write_all(&(len as u32).to_be_bytes()).await?;
    w.write_all(&[kind]).await?;
    w.write_all(payload).await?;
    w.flush().await?;
    Ok(())
}

async fn read_frame(r: &mut (impl AsyncRead + Unpin)) -> Result<(u8, Vec<u8>)> {
    let len = r.read_u32().await? as usize;
    if len == 0 || len > MAX_FRAME {
        bail!("invalid frame length {len}");
    }
    let kind = r.read_u8().await?;
    let mut payload = vec![0; len - 1];
    r.read_exact(&mut payload).await?;
    Ok((kind, payload))
}

impl Message {
    pub async fn write(&self, w: &mut (impl AsyncWrite + Unpin)) -> Result<()> {
        match self {
            Self::Hello(info) => write_frame(w, KIND_HELLO, &serde_json::to_vec(info)?).await,
            Self::Sync(bytes) => write_frame(w, KIND_SYNC, bytes).await,
        }
    }

    /// Not cancel safe.
    pub async fn read(r: &mut (impl AsyncRead + Unpin)) -> Result<Self> {
        match read_frame(r).await? {
            (KIND_HELLO, p) => Ok(Self::Hello(serde_json::from_slice(&p)?)),
            (KIND_SYNC, p) => Ok(Self::Sync(p)),
            (kind, _) => bail!("unexpected frame kind {kind}"),
        }
    }
}

pub(crate) async fn write_notice<T: Serialize>(
    w: &mut (impl AsyncWrite + Unpin),
    value: &T,
) -> Result<()> {
    write_frame(w, KIND_REVOKED, &serde_json::to_vec(value)?).await
}

pub(crate) async fn read_notice<T: DeserializeOwned>(
    r: &mut (impl AsyncRead + Unpin),
) -> Result<T> {
    match read_frame(r).await? {
        (KIND_REVOKED, p) => Ok(serde_json::from_slice(&p)?),
        (kind, _) => bail!("unexpected frame kind {kind}"),
    }
}

pub(crate) async fn write_untis<T: Serialize>(
    w: &mut (impl AsyncWrite + Unpin),
    value: &T,
) -> Result<()> {
    write_frame(w, KIND_UNTIS, &serde_json::to_vec(value)?).await
}

pub(crate) async fn read_untis<T: DeserializeOwned>(r: &mut (impl AsyncRead + Unpin)) -> Result<T> {
    match read_frame(r).await? {
        (KIND_UNTIS, p) => Ok(serde_json::from_slice(&p)?),
        (kind, _) => bail!("unexpected frame kind {kind}"),
    }
}

pub(crate) async fn write_pairing<T: Serialize>(
    w: &mut (impl AsyncWrite + Unpin),
    value: &T,
) -> Result<()> {
    write_frame(w, KIND_PAIRING, &serde_json::to_vec(value)?).await
}

pub(crate) async fn read_pairing<T: DeserializeOwned>(
    r: &mut (impl AsyncRead + Unpin),
) -> Result<T> {
    match read_frame(r).await? {
        (KIND_PAIRING, p) => Ok(serde_json::from_slice(&p)?),
        (kind, _) => bail!("unexpected frame kind {kind} during pairing"),
    }
}
