//! One-time pairing.
//!
//! Device A shows a code containing its addresses, its certificate fingerprint
//! and a random secret. Device B connects over TLS (already pinning A's
//! fingerprint from the code) and both prove they know the secret:
//!
//! ```text
//! B -> A  Hello     { nonce_b, B's info }
//! A -> B  Challenge { nonce_a, HMAC(secret, "responder" | transcript), A's info }
//! B -> A  Proof     { HMAC(secret, "joiner" | transcript) }
//! A -> B  Done
//! ```
//!
//! The transcript contains both nonces and both certificate fingerprints, so a
//! proof is useless on any other connection.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use anyhow::{Context, Result, anyhow, bail};
use data_encoding::BASE32_NOPAD;
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use tokio::io::{AsyncRead, AsyncWrite};

use crate::{
    identity::Fingerprint,
    wire::{read_pairing, write_pairing},
};

pub use crate::wire::DeviceInfo;

const CODE_PREFIX: &str = "SS1";
const MAX_ADDRESSES: usize = 8;

/// The contents of a pairing code.
#[derive(Clone, PartialEq, Eq)]
pub struct PairingCode {
    pub fingerprint: Fingerprint,
    pub secret: [u8; 16],
    pub port: u16,
    pub addresses: Vec<IpAddr>,
}

impl PairingCode {
    /// Upper-case base32, which QR codes store compactly.
    pub fn encode(&self) -> String {
        let mut b = Vec::new();
        b.extend_from_slice(&self.fingerprint.0);
        b.extend_from_slice(&self.secret);
        b.extend_from_slice(&self.port.to_be_bytes());
        for ip in self.addresses.iter().take(MAX_ADDRESSES) {
            match ip {
                IpAddr::V4(v4) => {
                    b.push(4);
                    b.extend_from_slice(&v4.octets());
                }
                IpAddr::V6(v6) => {
                    b.push(6);
                    b.extend_from_slice(&v6.octets());
                }
            }
        }
        format!("{CODE_PREFIX}{}", BASE32_NOPAD.encode(&b))
    }

    /// Accepts any case and ignores whitespace and dashes.
    pub fn decode(code: &str) -> Result<Self> {
        let cleaned: String = code
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .map(|c| c.to_ascii_uppercase())
            .collect();
        let body = cleaned
            .strip_prefix(CODE_PREFIX)
            .ok_or_else(|| anyhow!("not a pairing code (should start with {CODE_PREFIX})"))?;
        let bytes = BASE32_NOPAD
            .decode(body.as_bytes())
            .context("pairing code is damaged or incomplete")?;

        let mut rest = bytes.as_slice();
        let mut take = |n: usize| -> Result<&[u8]> {
            if rest.len() < n {
                bail!("pairing code is incomplete");
            }
            let (head, tail) = rest.split_at(n);
            rest = tail;
            Ok(head)
        };
        let fingerprint = Fingerprint(take(32)?.try_into()?);
        let secret = take(16)?.try_into()?;
        let port = u16::from_be_bytes(take(2)?.try_into()?);
        let mut addresses = Vec::new();
        while let Ok(tag) = take(1) {
            addresses.push(match tag[0] {
                4 => IpAddr::V4(Ipv4Addr::from(<[u8; 4]>::try_from(take(4)?)?)),
                6 => IpAddr::V6(Ipv6Addr::from(<[u8; 16]>::try_from(take(16)?)?)),
                other => bail!("unknown address type {other} in pairing code"),
            });
        }
        if addresses.is_empty() {
            bail!("pairing code contains no address");
        }
        Ok(Self {
            fingerprint,
            secret,
            port,
            addresses,
        })
    }
}

#[derive(Serialize, Deserialize)]
struct Hello {
    nonce: [u8; 32],
    info: DeviceInfo,
}

#[derive(Serialize, Deserialize)]
struct Challenge {
    nonce: [u8; 32],
    proof: [u8; 32],
    info: DeviceInfo,
}

#[derive(Serialize, Deserialize)]
struct Proof {
    proof: [u8; 32],
}

#[derive(Serialize, Deserialize)]
struct Done {
    ok: bool,
}

#[derive(Clone, Copy)]
struct Transcript {
    responder: Fingerprint,
    joiner: Fingerprint,
    responder_nonce: [u8; 32],
    joiner_nonce: [u8; 32],
}

impl Transcript {
    fn mac(&self, secret: &[u8; 16], role: &str) -> Hmac<Sha256> {
        let mut mac = Hmac::<Sha256>::new_from_slice(secret).expect("HMAC takes any key length");
        mac.update(b"schoolsync pairing v1");
        mac.update(role.as_bytes());
        mac.update(&self.responder.0);
        mac.update(&self.joiner.0);
        mac.update(&self.responder_nonce);
        mac.update(&self.joiner_nonce);
        mac
    }

    fn prove(&self, secret: &[u8; 16], role: &str) -> [u8; 32] {
        self.mac(secret, role).finalize().into_bytes().into()
    }

    fn check(&self, secret: &[u8; 16], role: &str, proof: &[u8; 32]) -> bool {
        // Constant-time comparison.
        self.mac(secret, role).verify_slice(proof).is_ok()
    }
}

fn nonce() -> Result<[u8; 32]> {
    let mut n = [0u8; 32];
    getrandom::fill(&mut n).map_err(|e| anyhow!("random: {e}"))?;
    Ok(n)
}

/// Device B: the one that typed in the code. Returns A's info.
pub async fn join(
    send: &mut (impl AsyncWrite + Unpin),
    recv: &mut (impl AsyncRead + Unpin),
    secret: &[u8; 16],
    my_fingerprint: Fingerprint,
    peer_fingerprint: Fingerprint,
    my_info: DeviceInfo,
    // Called before the proof is sent. From then on the other side may consider
    // the two paired, so this is the last chance to give up.
    commit: impl FnOnce() -> Result<()>,
) -> Result<DeviceInfo> {
    let my_nonce = nonce()?;
    write_pairing(
        send,
        &Hello {
            nonce: my_nonce,
            info: my_info,
        },
    )
    .await?;

    let challenge: Challenge = read_pairing(recv)
        .await
        .context("the other device ended pairing (code expired or already used?)")?;
    let transcript = Transcript {
        responder: peer_fingerprint,
        joiner: my_fingerprint,
        responder_nonce: challenge.nonce,
        joiner_nonce: my_nonce,
    };
    if !transcript.check(secret, "responder", &challenge.proof) {
        bail!("pairing failed: the other device does not know the secret");
    }
    commit()?;
    write_pairing(
        send,
        &Proof {
            proof: transcript.prove(secret, "joiner"),
        },
    )
    .await?;

    let done: Done = read_pairing(recv)
        .await
        .context("the other device rejected the pairing code")?;
    if !done.ok {
        bail!("the other device rejected the pairing code");
    }
    Ok(challenge.info)
}

#[derive(Debug, PartialEq, Eq)]
pub enum RespondError {
    /// The other side does not know the secret.
    WrongSecret,
    /// Anything else: I/O, protocol, or `accept` refusing.
    Other(String),
}

impl std::fmt::Display for RespondError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::WrongSecret => f.write_str("wrong pairing secret"),
            Self::Other(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for RespondError {}

/// Device A: the one showing the code.
///
/// `accept` is called once B has proven knowledge of the secret, before B is
/// told that pairing succeeded. It should consume the secret and store B.
pub async fn respond(
    send: &mut (impl AsyncWrite + Unpin),
    recv: &mut (impl AsyncRead + Unpin),
    secret: &[u8; 16],
    my_fingerprint: Fingerprint,
    peer_fingerprint: Fingerprint,
    my_info: DeviceInfo,
    accept: impl FnOnce(&DeviceInfo) -> Result<()>,
) -> Result<DeviceInfo, RespondError> {
    let other = |e: anyhow::Error| RespondError::Other(format!("{e:#}"));

    let hello: Hello = read_pairing(recv).await.map_err(other)?;
    let my_nonce = nonce().map_err(other)?;
    let transcript = Transcript {
        responder: my_fingerprint,
        joiner: peer_fingerprint,
        responder_nonce: my_nonce,
        joiner_nonce: hello.nonce,
    };
    write_pairing(
        send,
        &Challenge {
            nonce: my_nonce,
            proof: transcript.prove(secret, "responder"),
            info: my_info,
        },
    )
    .await
    .map_err(other)?;

    // A joiner with the wrong secret notices our proof does not verify and
    // hangs up, so a missing proof counts as a wrong secret too.
    let proof: Proof = read_pairing(recv)
        .await
        .map_err(|_| RespondError::WrongSecret)?;
    if !transcript.check(secret, "joiner", &proof.proof) {
        let _ = write_pairing(send, &Done { ok: false }).await;
        return Err(RespondError::WrongSecret);
    }
    accept(&hello.info).map_err(other)?;
    write_pairing(send, &Done { ok: true })
        .await
        .map_err(other)?;
    Ok(hello.info)
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Fingerprint = Fingerprint([0xaa; 32]);
    const B: Fingerprint = Fingerprint([0xbb; 32]);

    fn info(name: &str) -> DeviceInfo {
        DeviceInfo {
            name: name.into(),
            port: 47600,
            addresses: vec!["192.168.1.2".parse().unwrap()],
            schema_version: 1,
        }
    }

    /// Run both sides over an in-memory pipe.
    async fn handshake(
        a_secret: [u8; 16],
        b_secret: [u8; 16],
        // The fingerprint B believes A has.
        b_sees: Fingerprint,
    ) -> (Result<DeviceInfo, RespondError>, Result<DeviceInfo>, bool) {
        let (a_io, b_io) = tokio::io::duplex(4096);
        let (mut a_recv, mut a_send) = tokio::io::split(a_io);
        let (mut b_recv, mut b_send) = tokio::io::split(b_io);
        let mut accepted = false;
        let a = async {
            let r = respond(&mut a_send, &mut a_recv, &a_secret, A, B, info("a"), |_| {
                accepted = true;
                Ok(())
            })
            .await;
            drop((a_send, a_recv));
            r
        };
        let b = async {
            let r = join(
                &mut b_send,
                &mut b_recv,
                &b_secret,
                B,
                b_sees,
                info("b"),
                || Ok(()),
            )
            .await;
            drop((b_send, b_recv));
            r
        };
        let (a, b) = tokio::join!(a, b);
        (a, b, accepted)
    }

    #[tokio::test]
    async fn correct_secret_pairs_both_sides() {
        let (a, b, accepted) = handshake([7; 16], [7; 16], A).await;
        assert_eq!(a.unwrap().name, "b");
        assert_eq!(b.unwrap().name, "a");
        assert!(accepted);
    }

    #[tokio::test]
    async fn wrong_secret_is_rejected() {
        let (a, b, accepted) = handshake([7; 16], [8; 16], A).await;
        assert_eq!(a.unwrap_err(), RespondError::WrongSecret);
        assert!(b.is_err());
        assert!(!accepted);
    }

    #[tokio::test]
    async fn proof_is_bound_to_certificates() {
        // Same secret, but B is talking to a different certificate (as with a
        // relay in the middle).
        let (a, b, accepted) = handshake([7; 16], [7; 16], Fingerprint([0xcc; 32])).await;
        assert!(a.is_err());
        assert!(b.is_err());
        assert!(!accepted);
    }

    /// A joiner that skips verifying us and sends a made-up proof.
    #[tokio::test]
    async fn forged_proof_is_rejected() {
        let (a_io, b_io) = tokio::io::duplex(4096);
        let (mut a_recv, mut a_send) = tokio::io::split(a_io);
        let (mut b_recv, mut b_send) = tokio::io::split(b_io);
        let attacker = async {
            write_pairing(
                &mut b_send,
                &Hello {
                    nonce: [1; 32],
                    info: info("evil"),
                },
            )
            .await
            .unwrap();
            let _: Challenge = read_pairing(&mut b_recv).await.unwrap();
            write_pairing(&mut b_send, &Proof { proof: [0; 32] })
                .await
                .unwrap();
            let done: Done = read_pairing(&mut b_recv).await.unwrap();
            assert!(!done.ok);
        };
        let server = respond(&mut a_send, &mut a_recv, &[7; 16], A, B, info("a"), |_| {
            panic!("must not accept")
        });
        let (result, ()) = tokio::join!(server, attacker);
        assert_eq!(result.unwrap_err(), RespondError::WrongSecret);
    }

    #[test]
    fn code_round_trip() {
        let code = PairingCode {
            fingerprint: A,
            secret: [9; 16],
            port: 47600,
            addresses: vec![
                "192.168.1.2".parse().unwrap(),
                "fd7a:115c:a1e0::5".parse().unwrap(),
            ],
        };
        let text = code.encode();
        assert!(PairingCode::decode(&text).unwrap() == code);
        // Typed by hand: lower case, line breaks, dashes.
        let messy = format!(" {}-\n{} ", text[..10].to_lowercase(), &text[10..]);
        assert!(PairingCode::decode(&messy).unwrap() == code);
    }

    #[test]
    fn bad_codes_are_errors() {
        for bad in ["", "hello", "SS1", "SS1AAAA", "SS1!!!!"] {
            assert!(PairingCode::decode(bad).is_err(), "{bad:?}");
        }
    }
}
