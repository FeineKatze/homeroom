//! Mutual TLS with pinned certificate fingerprints.
//!
//! There is no certificate authority. A certificate is accepted only if its
//! SHA-256 fingerprint is one we expect, and the TLS handshake signature
//! proves the other side holds the matching private key.

use std::{sync::Arc, time::Duration};

use anyhow::{Result, anyhow};
use quinn::crypto::rustls::{QuicClientConfig, QuicServerConfig};
use rustls::{
    CertificateError, DigitallySignedStruct, DistinguishedName, Error, SignatureScheme,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature},
    pki_types::{CertificateDer, ServerName, UnixTime},
    server::danger::{ClientCertVerified, ClientCertVerifier},
};

use crate::identity::{Fingerprint, Identity};

/// Normal sync connections between paired devices.
pub const ALPN_SYNC: &[u8] = b"schoolsync/1";
/// The one-time pairing handshake.
pub const ALPN_PAIR: &[u8] = b"schoolsync-pair/1";
/// Handing over the WebUntis login. A protocol of its own, so that an app too
/// old for it refuses the connection before anything is sent.
pub const ALPN_UNTIS: &[u8] = b"schoolsync-untis/1";

/// Telling a revoked device that it is, and nothing else.
pub const ALPN_REVOKED: &[u8] = b"schoolsync-revoked/1";

/// Decides whether to let a client with this certificate through TLS.
pub type AllowClient = Arc<dyn Fn(Fingerprint) -> bool + Send + Sync>;

// rustls prefers aws-lc-rs (it has post-quantum key exchange), but that needs
// cmake and a C toolchain setup per target. ring cross-compiles to Windows and
// Android without extra tooling.
#[allow(deprecated)]
fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

fn rejected() -> Error {
    Error::InvalidCertificate(CertificateError::ApplicationVerificationFailure)
}

fn transport_config() -> Arc<quinn::TransportConfig> {
    let mut t = quinn::TransportConfig::default();
    t.keep_alive_interval(Some(Duration::from_secs(2)));
    // Short, so "offline" shows up quickly.
    t.max_idle_timeout(Some(
        Duration::from_secs(6).try_into().expect("valid timeout"),
    ));
    Arc::new(t)
}

/// Server side: client certificates are mandatory and filtered by `allow`.
pub fn server_config(identity: &Identity, allow: AllowClient) -> Result<quinn::ServerConfig> {
    let provider = provider();
    let verifier = Arc::new(PinnedClients {
        allow,
        provider: provider.clone(),
    });
    let mut tls = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_client_cert_verifier(verifier)
        .with_single_cert(vec![identity.cert()], identity.key())?;
    tls.alpn_protocols = vec![
        ALPN_SYNC.to_vec(),
        ALPN_PAIR.to_vec(),
        ALPN_UNTIS.to_vec(),
        ALPN_REVOKED.to_vec(),
    ];

    let quic = QuicServerConfig::try_from(tls).map_err(|e| anyhow!("server TLS: {e}"))?;
    let mut config = quinn::ServerConfig::with_crypto(Arc::new(quic));
    config.transport_config(transport_config());
    Ok(config)
}

/// Client side: only a server with exactly the `expected` certificate is
/// accepted.
pub fn client_config(
    identity: &Identity,
    expected: Fingerprint,
    alpn: &[u8],
) -> Result<quinn::ClientConfig> {
    let provider = provider();
    let verifier = Arc::new(PinnedServer {
        expected,
        provider: provider.clone(),
    });
    let mut tls = rustls::ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_client_auth_cert(vec![identity.cert()], identity.key())?;
    tls.alpn_protocols = vec![alpn.to_vec()];

    let quic = QuicClientConfig::try_from(tls).map_err(|e| anyhow!("client TLS: {e}"))?;
    let mut config = quinn::ClientConfig::new(Arc::new(quic));
    config.transport_config(transport_config());
    Ok(config)
}

/// The certificate the other side of `conn` authenticated with.
pub fn peer_certificate(conn: &quinn::Connection) -> Result<CertificateDer<'static>> {
    conn.peer_identity()
        .and_then(|id| id.downcast::<Vec<CertificateDer<'static>>>().ok())
        .and_then(|certs| certs.first().cloned())
        .ok_or_else(|| anyhow!("peer sent no certificate"))
}

/// The protocol negotiated for an incoming connection.
pub fn alpn_of(conn: &quinn::Connection) -> Option<Vec<u8>> {
    conn.handshake_data()?
        .downcast::<quinn::crypto::rustls::HandshakeData>()
        .ok()?
        .protocol
}

#[derive(Debug)]
struct PinnedServer {
    expected: Fingerprint,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for PinnedServer {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        if Fingerprint::of_cert(end_entity) == self.expected {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rejected())
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

struct PinnedClients {
    allow: AllowClient,
    provider: Arc<CryptoProvider>,
}

impl std::fmt::Debug for PinnedClients {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PinnedClients")
    }
}

impl ClientCertVerifier for PinnedClients {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _now: UnixTime,
    ) -> Result<ClientCertVerified, Error> {
        if (self.allow)(Fingerprint::of_cert(end_entity)) {
            Ok(ClientCertVerified::assertion())
        } else {
            Err(rejected())
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}
