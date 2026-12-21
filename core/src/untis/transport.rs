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

/// GET an `https` address as text, at most `limit` bytes of it. The address is
/// kept out of errors: a calendar's link is often all it takes to read it.
pub(crate) fn download(url: &str, limit: usize) -> Result<String> {
    let unavailable = |why: String| {
        fail(
            ErrorCode::CalendarUnavailable,
            format!("cannot download the calendar: {why}"),
        )
    };
    let why = |e: ureq::Error| match e {
        ureq::Error::StatusCode(status) => format!("the server answered {status}"),
        ureq::Error::Timeout(_) => "the server took too long".into(),
        ureq::Error::HostNotFound => "there is no such server".into(),
        ureq::Error::BadUri(_) | ureq::Error::Http(_) => "this is not a link".into(),
        ureq::Error::BodyExceedsLimit(_) => "it is too large".into(),
        _ => "no connection to the server".into(),
    };
    // Sets up the same TLS as for WebUntis.
    let agent = Https::new().agent;
    let mut response = agent
        .get(url)
        .config()
        .https_only(true)
        .http_status_as_error(true)
        .build()
        .call()
        .map_err(|e| unavailable(why(e)))?;
    response
        .body_mut()
        .with_config()
        .limit(limit as u64)
        .lossy_utf8(true)
        .read_to_string()
        .map_err(|e| unavailable(why(e)))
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
