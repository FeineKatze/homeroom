//! The documented JSON-RPC API (`/WebUntis/jsonrpc.do`): a session from
//! `authenticate`, then calls that carry it as a cookie.

use std::sync::Mutex;

use anyhow::Result;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};

use super::model::{Identity, UntisConfig};
use super::transport::Transport;
use crate::error::{ErrorCode, fail};

/// "Not authenticated": the session is gone, log in again.
const NOT_AUTHENTICATED: i64 = -8520;
const BAD_CREDENTIALS: i64 = -8504;
/// "No allowed date" and "no right for timetable".
const NOT_ALLOWED: [i64; 2] = [-7004, -8509];

struct Session {
    cookie: String,
    identity: Identity,
}

enum Failure {
    Rpc { code: i64, message: String },
    Other(anyhow::Error),
}

pub(crate) struct Rpc<T> {
    transport: T,
    url: String,
    config: UntisConfig,
    password: String,
    session: Mutex<Option<Session>>,
    /// WebUntis said no to this password.
    refused: AtomicBool,
}

impl<T: Transport> Rpc<T> {
    pub fn new(transport: T, config: UntisConfig, password: String) -> Result<Self> {
        config.check()?;
        let url = format!(
            "https://{}/WebUntis/jsonrpc.do?school={}",
            config.host()?,
            percent_encode(config.school.trim())
        );
        Ok(Self {
            transport,
            url,
            config,
            password,
            session: Mutex::new(None),
            refused: AtomicBool::new(false),
        })
    }

    /// Log in if there is no session yet.
    pub fn identity(&self) -> Result<Identity> {
        self.with_session(|s| s.identity.clone())
    }

    fn with_session<R>(&self, f: impl FnOnce(&Session) -> R) -> Result<R> {
        let mut session = self.session.lock().unwrap();
        if session.is_none() {
            // A refused password is not sent again: schools lock accounts after
            // some wrong ones. Logging in anew makes a new client.
            let refused = || Failure::Rpc {
                code: BAD_CREDENTIALS,
                message: String::new(),
            };
            if self.refused.load(Ordering::Relaxed) {
                return Err(map_failure(refused()));
            }
            *session = Some(
                self.login()
                    .inspect_err(|e| {
                        if matches!(e, Failure::Rpc { code, .. } if *code == BAD_CREDENTIALS) {
                            self.refused.store(true, Ordering::Relaxed);
                        }
                    })
                    .map_err(map_failure)?,
            );
        }
        Ok(f(session.as_ref().unwrap()))
    }

    fn login(&self) -> Result<Session, Failure> {
        let result = self.raw(
            "authenticate",
            json!({ "user": self.config.user.trim(), "password": self.password, "client": "homeroom" }),
            None,
        )?;
        let id = result["sessionId"].as_str().unwrap_or_default();
        let number = |key: &str| result[key].as_u64().unwrap_or(0) as u32;
        if id.is_empty() {
            return Err(Failure::Other(fail(
                ErrorCode::UntisUnavailable,
                "WebUntis sent no session",
            )));
        }
        Ok(Session {
            cookie: format!("JSESSIONID={id}"),
            identity: Identity {
                person_type: number("personType"),
                person_id: number("personId"),
                class_id: number("klasseId"),
            },
        })
    }

    /// One call of the API. Logs in first, and once more if the session ran out.
    pub fn call(&self, method: &str, params: Value) -> Result<Value> {
        for attempt in 0..2 {
            let cookie = self.with_session(|s| s.cookie.clone())?;
            match self.raw(method, params.clone(), Some(&cookie)) {
                Ok(result) => return Ok(result),
                Err(Failure::Rpc { code, .. }) if code == NOT_AUTHENTICATED && attempt == 0 => {
                    *self.session.lock().unwrap() = None;
                }
                Err(failure) => return Err(map_failure(failure)),
            }
        }
        unreachable!("the second attempt returns")
    }

    /// Say goodbye, as far as that works. Never fails.
    pub fn logout(&self) {
        let session = self.session.lock().unwrap().take();
        if let Some(session) = session {
            let _ = self.raw("logout", json!({}), Some(&session.cookie));
        }
    }

    fn raw(&self, method: &str, params: Value, cookie: Option<&str>) -> Result<Value, Failure> {
        let body = json!({ "id": "1", "method": method, "params": params, "jsonrpc": "2.0" });
        let text = self
            .transport
            .post(&self.url, cookie, &body.to_string())
            .map_err(Failure::Other)?;
        let answer: Value = serde_json::from_str(&text).map_err(|_| {
            Failure::Other(fail(
                ErrorCode::UntisUnavailable,
                "WebUntis did not answer with JSON (is the server right?)",
            ))
        })?;
        if let Some(error) = answer.get("error") {
            return Err(Failure::Rpc {
                code: error["code"].as_i64().unwrap_or(0),
                message: error["message"].as_str().unwrap_or("").to_string(),
            });
        }
        Ok(answer["result"].clone())
    }
}

fn map_failure(failure: Failure) -> anyhow::Error {
    match failure {
        Failure::Other(e) => e,
        Failure::Rpc { code, .. } if code == BAD_CREDENTIALS => fail(
            ErrorCode::UntisLoginFailed,
            "WebUntis refused the user name or password",
        ),
        Failure::Rpc { code, message } if NOT_ALLOWED.contains(&code) => fail(
            ErrorCode::UntisNotAllowed,
            format!("WebUntis does not allow that: {message}"),
        ),
        Failure::Rpc { code, message } => fail(
            ErrorCode::UntisUnavailable,
            format!("WebUntis said: {message} ({code})"),
        ),
    }
}

/// The unreserved characters stay; everything else becomes `%XX`.
fn percent_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
