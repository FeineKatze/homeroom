//! Handing the WebUntis login to another paired device.
//!
//! The sender dials the chosen device (mutual TLS with pinned certificates, as
//! for sync) on a protocol of its own and sends the login once. The receiver
//! keeps it in memory only, asks its user, and stores it only after logging in
//! with it. It is never part of the synced document, a file or the log.

use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;

use super::model::UntisConfig;
use crate::error::{ErrorCode, code_of, fail};
use crate::{Device, Event};

/// What crosses the wire. No `Debug`: it holds the password.
#[derive(Serialize, Deserialize)]
pub(crate) struct Login {
    pub server: String,
    pub school: String,
    pub user: String,
    pub password: String,
}

/// The receiver's answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Reply {
    Taken,
    Declined,
    /// Accepted, but it could not log in with it or keep it.
    Failed,
    /// Already asking about another one.
    Busy,
}

/// A login another device offers, waiting for this device's user.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UntisOffer {
    pub id: u32,
    /// The sending device's name, as this device knows it.
    pub from: String,
    pub server: String,
    pub user: String,
    /// This device has a login now, which accepting replaces.
    pub replaces: bool,
}

pub(crate) struct Pending {
    offer: UntisOffer,
    login: Login,
    reply: oneshot::Sender<Reply>,
}

impl Device {
    /// The login waiting to be accepted or declined, if any.
    pub fn untis_offer(&self) -> Option<UntisOffer> {
        let pending = self.untis.offer.lock().unwrap();
        pending.as_ref().map(|p| p.offer.clone())
    }

    /// Take over the offered login, or not. Taking it over logs in, which talks
    /// to the network and blocks.
    pub fn untis_answer(&self, id: u32, accept: bool) -> anyhow::Result<()> {
        let pending = {
            let mut slot = self.untis.offer.lock().unwrap();
            match slot.take() {
                Some(p) if p.offer.id == id => p,
                other => {
                    *slot = other;
                    return Err(fail(ErrorCode::NotFound, "that offer is gone"));
                }
            }
        };
        self.emit(Event::UntisOfferEnded);
        let Pending { login, reply, .. } = pending;
        if !accept {
            let _ = reply.send(Reply::Declined);
            return Ok(());
        }
        let config = UntisConfig {
            server: login.server,
            school: login.school,
            user: login.user,
        };
        let result = self.untis_connect(config, &login.password);
        if let Err(e) = &result {
            tracing::debug!("the offered WebUntis login did not work: {:?}", code_of(e));
        }
        let _ = reply.send(match result {
            Ok(_) => Reply::Taken,
            Err(_) => Reply::Failed,
        });
        result.map(drop)
    }

    /// Keep an offer until it is answered. `None` while another one waits.
    pub(crate) fn untis_put_offer(
        &self,
        from: &str,
        login: Login,
    ) -> Option<(u32, oneshot::Receiver<Reply>)> {
        let replaces = self.untis_config().is_some();
        let mut slot = self.untis.offer.lock().unwrap();
        if slot.is_some() {
            return None;
        }
        let id = self.untis.next_offer();
        let (reply, answer) = oneshot::channel();
        let offer = UntisOffer {
            id,
            from: from.to_string(),
            server: login.server.clone(),
            user: login.user.clone(),
            replaces,
        };
        *slot = Some(Pending {
            offer,
            login,
            reply,
        });
        Some((id, answer))
    }

    /// The sender gave up, or nobody answered in time.
    pub(crate) fn untis_drop_offer(&self, id: u32) {
        let dropped = self
            .untis
            .offer
            .lock()
            .unwrap()
            .take_if(|p| p.offer.id == id);
        if dropped.is_some() {
            self.emit(Event::UntisOfferEnded);
        }
    }

    /// The login to send: the settings and the password from the keystore.
    pub(crate) fn untis_login_to_send(&self) -> anyhow::Result<Login> {
        let config = self
            .untis_config()
            .ok_or_else(|| fail(ErrorCode::UntisNotSetUp, "WebUntis is not set up"))?;
        let password = self.untis_password()?;
        Ok(Login {
            server: config.server,
            school: config.school,
            user: config.user,
            password,
        })
    }
}
