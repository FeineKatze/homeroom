//! The one place that talks HTTPS. Everything else gets answers through the
//! [`Transport`] trait, so that tests never need a network.

use std::time::Duration;

use anyhow::{Context, Result};

use crate::error::{ErrorCode, fail};

pub trait Transport: Send + Sync {
    /// POST `body` as JSON to `url`, with a `Cookie` header if given. Returns the
    /// response body, whatever the HTTP status (WebUntis reports errors inside it).
    fn post(&self, url: &str, cookie: Option<&str>, body: &str) -> Result<String>;
}

impl<T: Transport + ?Sized> Transport for std::sync::Arc<T> {
    fn post(&self, url: &str, cookie: Option<&str>, body: &str) -> Result<String> {
        (**self).post(url, cookie, body)
    }
}

/// `ureq`, with the `ring` crypto the rest of the crate uses and bundled root
/// certificates, so that it behaves the same on every platform.
pub struct Https {
    agent: ureq::Agent,
}

impl Https {
    // Same choice as `tls.rs`: ring, not aws-lc.
    #[allow(deprecated)]
    pub fn new() -> Self {
        // ureq asks rustls for its default provider. Fails if another one was
        // installed already, which is fine.
        let _ = rustls::crypto::ring::default_provider().install_default();
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .http_status_as_error(false)
            .user_agent("homeroom")
            .build()
            .into();
        Self { agent }
    }
}

impl Default for Https {
    fn default() -> Self {
        Self::new()
    }
}

impl Transport for Https {
    fn post(&self, url: &str, cookie: Option<&str>, body: &str) -> Result<String> {
        let mut request = self
            .agent
            .post(url)
            .header("content-type", "application/json");
        if let Some(cookie) = cookie {
            request = request.header("cookie", cookie);
        }
        let unavailable = |e: ureq::Error| {
            fail(
                ErrorCode::UntisUnavailable,
                format!("cannot reach WebUntis: {e}"),
            )
        };
        let mut response = request.send(body).map_err(unavailable)?;
        response
            .body_mut()
            .read_to_string()
            .map_err(unavailable)
            .context("reading the WebUntis answer")
    }
}
