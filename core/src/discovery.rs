//! Finding paired peers.
//!
//! A [`PeerLocator`] answers "where might this peer be right now?". The node
//! asks all of them, dials every candidate and lets TLS pinning decide whether
//! the thing at that address really is the peer. Add new discovery methods by
//! implementing the trait.

use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    str::FromStr,
    sync::{Arc, Mutex},
};

use anyhow::{Result, anyhow, bail};
use mdns_sd::{IfKind, ServiceDaemon, ServiceEvent, ServiceInfo};
use serde::{Deserialize, Serialize};

use crate::{ConnPath, addr::is_tailnet, store::TrustedPeer};

pub const SERVICE_TYPE: &str = "_schoolsync._udp.local.";

/// Which locators are used.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiscoveryMode {
    /// Only what LAN discovery finds.
    Lan,
    /// LAN discovery; fall back to known addresses if that has not led to a
    /// connection within a few seconds.
    #[default]
    Auto,
    /// LAN discovery and known addresses, both from the start.
    Known,
}

impl FromStr for DiscoveryMode {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "lan" => Ok(Self::Lan),
            "auto" => Ok(Self::Auto),
            "known" => Ok(Self::Known),
            other => bail!("unknown discovery mode {other:?} (lan, auto, known)"),
        }
    }
}

/// A place to try dialing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    /// IP address or host name.
    pub host: String,
    pub port: u16,
    pub path: ConnPath,
}

impl Candidate {
    fn from_addr(addr: SocketAddr, path: ConnPath) -> Self {
        Self {
            host: addr.ip().to_string(),
            port: addr.port(),
            path,
        }
    }
}

pub trait PeerLocator: Send + Sync {
    fn name(&self) -> &'static str;

    /// Fallback locators are skipped in LAN-only mode and delayed in auto mode.
    fn is_fallback(&self) -> bool;

    /// Current candidates for `peer`. Must not block: locators that need I/O
    /// do it in the background and answer from a cache.
    fn locate(&self, peer: &TrustedPeer) -> Vec<Candidate>;

    /// Release network resources.
    fn shutdown(&self) {}
}

/// Parse `ip`, `ip:port`, `[v6]:port`, `host` or `host:port`.
pub(crate) fn parse_host_port(s: &str, default_port: u16) -> Result<(String, u16)> {
    let s = s.trim();
    if let Ok(addr) = s.parse::<SocketAddr>() {
        return Ok((addr.ip().to_string(), addr.port()));
    }
    if let Ok(ip) = s.trim_matches(['[', ']']).parse::<IpAddr>() {
        return Ok((ip.to_string(), default_port));
    }
    let (host, port) = match s.rsplit_once(':') {
        Some((host, port)) => (
            host,
            port.parse().map_err(|_| anyhow!("invalid port in {s:?}"))?,
        ),
        None => (s, default_port),
    };
    let valid = !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    if !valid {
        bail!("invalid address {s:?}");
    }
    Ok((host.to_string(), port))
}

// --- stored addresses -------------------------------------------------------

/// Addresses we already know: tailnet addresses the peer reported earlier and
/// addresses the user typed in. Plain IP dialing; needs no Tailscale tooling.
pub struct KnownAddressLocator;

impl PeerLocator for KnownAddressLocator {
    fn name(&self) -> &'static str {
        "known addresses"
    }

    fn is_fallback(&self) -> bool {
        true
    }

    fn locate(&self, peer: &TrustedPeer) -> Vec<Candidate> {
        let manual = peer.manual_addresses.iter().filter_map(|a| {
            let (host, port) = parse_host_port(a, peer.port).ok()?;
            Some(Candidate {
                host,
                port,
                path: ConnPath::Manual,
            })
        });
        let tailnet = peer
            .addresses
            .iter()
            .filter(|a| a.tailnet)
            .map(|a| Candidate::from_addr(a.addr, ConnPath::Tailnet));
        manual.chain(tailnet).collect()
    }
}

// --- mDNS -------------------------------------------------------------------

#[derive(Clone)]
struct Sighting {
    fingerprint: String,
    addresses: Vec<SocketAddr>,
}

/// Keyed by mDNS full name.
type Sightings = Arc<Mutex<HashMap<String, Sighting>>>;

/// Advertises this device and browses for others on the local network.
pub struct MdnsLocator {
    daemon: ServiceDaemon,
    sightings: Sightings,
}

impl MdnsLocator {
    /// `on_found` is called with a fingerprint and addresses whenever a
    /// service appears or changes. Must be called within a tokio runtime.
    pub fn start(
        device_id: &str,
        fingerprint_hex: &str,
        port: u16,
        include_loopback: bool,
        on_found: impl Fn(&str, &[SocketAddr]) + Send + 'static,
    ) -> Result<Self> {
        let daemon = ServiceDaemon::new()?;
        if !include_loopback {
            daemon.disable_interface(vec![IfKind::LoopbackV4, IfKind::LoopbackV6])?;
        }

        let properties = [("id", device_id), ("fp", fingerprint_hex)];
        let service = ServiceInfo::new(
            SERVICE_TYPE,
            device_id,
            &format!("{device_id}.local."),
            if include_loopback {
                IpAddr::V4(Ipv4Addr::LOCALHOST).to_string()
            } else {
                String::new()
            },
            port,
            &properties[..],
        )?
        .enable_addr_auto();
        daemon.register(service)?;

        let receiver = daemon.browse(SERVICE_TYPE)?;
        let sightings: Sightings = Default::default();
        let seen = sightings.clone();
        let own = fingerprint_hex.to_string();
        // Ends when the daemon shuts down and closes the channel.
        tokio::spawn(async move {
            while let Ok(event) = receiver.recv_async().await {
                match event {
                    ServiceEvent::ServiceResolved(service) => {
                        let Some(fp) = service.get_property_val_str("fp") else {
                            continue;
                        };
                        if fp == own {
                            continue;
                        }
                        let mut addresses: Vec<SocketAddr> = service
                            .get_addresses()
                            .iter()
                            .map(|a| a.to_ip_addr())
                            // Link-local IPv6 is unusable without a scope id.
                            .filter(|ip| match ip {
                                IpAddr::V6(v6) => !v6.is_unicast_link_local(),
                                IpAddr::V4(_) => true,
                            })
                            .map(|ip| SocketAddr::new(ip, service.get_port()))
                            .collect();
                        addresses.sort_by_key(|a| (a.is_ipv6(), *a));
                        if addresses.is_empty() {
                            continue;
                        }
                        on_found(fp, &addresses);
                        lock(&seen).insert(
                            service.get_fullname().to_string(),
                            Sighting {
                                fingerprint: fp.to_string(),
                                addresses,
                            },
                        );
                    }
                    ServiceEvent::ServiceRemoved(_, fullname) => {
                        lock(&seen).remove(&fullname);
                    }
                    _ => {}
                }
            }
        });

        Ok(Self { daemon, sightings })
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl PeerLocator for MdnsLocator {
    fn name(&self) -> &'static str {
        "mDNS"
    }

    fn is_fallback(&self) -> bool {
        false
    }

    fn locate(&self, peer: &TrustedPeer) -> Vec<Candidate> {
        // The fingerprint in the TXT record is only a hint for whom to dial;
        // TLS verifies it.
        lock(&self.sightings)
            .values()
            .filter(|s| s.fingerprint == peer.fingerprint)
            .flat_map(|s| s.addresses.iter())
            .map(|addr| {
                let path = if is_tailnet(addr.ip()) {
                    ConnPath::Tailnet
                } else {
                    ConnPath::Lan
                };
                Candidate::from_addr(*addr, path)
            })
            .collect()
    }

    fn shutdown(&self) {
        // Sends "goodbye" packets so peers drop us immediately.
        if let Ok(done) = self.daemon.shutdown() {
            let _ = done.recv_timeout(std::time::Duration::from_millis(500));
        }
    }
}

// --- Tailscale CLI (desktop only, optional) ---------------------------------

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub use tailscale::TailscaleLocator;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod tailscale {
    use std::{net::IpAddr, sync::Weak, time::Duration};

    use super::*;

    #[derive(Debug, Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Status {
        #[serde(default)]
        peer: Option<HashMap<String, TsPeer>>,
    }

    #[derive(Debug, Clone, Deserialize)]
    struct TsPeer {
        #[serde(rename = "HostName", default)]
        host_name: String,
        /// MagicDNS name with a trailing dot.
        #[serde(rename = "DNSName", default)]
        dns_name: String,
        #[serde(rename = "TailscaleIPs", default)]
        ips: Option<Vec<IpAddr>>,
        #[serde(rename = "Online", default = "yes")]
        online: bool,
    }

    fn yes() -> bool {
        true
    }

    /// Limit on nodes tried when none can be identified.
    const MAX_GUESSES: usize = 20;

    impl TsPeer {
        /// Is this tailnet node the paired peer? Matched by a shared IP, or by
        /// name. A wrong match is harmless: TLS rejects it.
        fn matches(&self, peer: &TrustedPeer) -> bool {
            let ips = self.ips.as_deref().unwrap_or_default();
            let shares_ip = peer.addresses.iter().any(|a| ips.contains(&a.addr.ip()));
            let magic_name = self.dns_name.split('.').next().unwrap_or_default();
            shares_ip
                || [self.host_name.as_str(), magic_name]
                    .iter()
                    .any(|n| !n.is_empty() && n.eq_ignore_ascii_case(&peer.name))
        }
    }

    fn parse(json: &[u8]) -> Result<Vec<TsPeer>> {
        let status: Status = serde_json::from_slice(json)?;
        Ok(status.peer.unwrap_or_default().into_values().collect())
    }

    /// Reads `tailscale status --json` if the CLI exists. Does nothing
    /// otherwise.
    ///
    /// A node is recognised by a shared IP address or by its name. If no node
    /// is, every online one is a candidate: device names rarely match (a phone
    /// may be "Android device" here), and TLS only accepts the real peer.
    pub struct TailscaleLocator {
        peers: Arc<Mutex<Vec<TsPeer>>>,
    }

    impl TailscaleLocator {
        /// `command` is the program and any leading arguments, normally just
        /// `tailscale`. Must be called within a tokio runtime.
        pub fn start(command: Vec<String>) -> Arc<Self> {
            let peers: Arc<Mutex<Vec<TsPeer>>> = Default::default();
            let weak: Weak<Mutex<Vec<TsPeer>>> = Arc::downgrade(&peers);
            tokio::spawn(async move {
                loop {
                    let result = query(&command).await;
                    let Some(peers) = weak.upgrade() else { return };
                    match result {
                        Ok(found) => *lock(&peers) = found,
                        Err(Unavailable::NotInstalled) => {
                            tracing::debug!("no tailscale CLI");
                            return;
                        }
                        Err(Unavailable::Failed(e)) => {
                            tracing::debug!("tailscale status failed: {e}");
                            lock(&peers).clear();
                        }
                    }
                    drop(peers);
                    tokio::time::sleep(Duration::from_secs(30)).await;
                }
            });
            Arc::new(Self { peers })
        }

        /// Ask once and wait for the answer, for diagnostics.
        pub async fn query_now(command: &[String]) -> Result<Self> {
            match query(command).await {
                Ok(peers) => Ok(Self {
                    peers: Arc::new(Mutex::new(peers)),
                }),
                Err(Unavailable::NotInstalled) => bail!("the tailscale CLI is not installed"),
                Err(Unavailable::Failed(e)) => bail!("tailscale status failed: {e}"),
            }
        }
    }

    enum Unavailable {
        NotInstalled,
        Failed(String),
    }

    async fn query(program: &[String]) -> Result<Vec<TsPeer>, Unavailable> {
        let (name, leading) = program.split_first().ok_or(Unavailable::NotInstalled)?;
        let mut command = tokio::process::Command::new(name);
        command
            .args(leading)
            .args(["status", "--json"])
            .kill_on_drop(true);
        // Don't flash a console window from the GUI app.
        #[cfg(windows)]
        command.creation_flags(0x0800_0000);
        let output = tokio::time::timeout(Duration::from_secs(5), command.output())
            .await
            .map_err(|_| Unavailable::Failed("timed out".into()))?
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => Unavailable::NotInstalled,
                _ => Unavailable::Failed(e.to_string()),
            })?;
        if !output.status.success() {
            return Err(Unavailable::Failed(
                String::from_utf8_lossy(&output.stderr).trim().to_string(),
            ));
        }
        parse(&output.stdout).map_err(|e| Unavailable::Failed(e.to_string()))
    }

    impl PeerLocator for TailscaleLocator {
        fn name(&self) -> &'static str {
            "tailscale status"
        }

        fn is_fallback(&self) -> bool {
            true
        }

        fn locate(&self, peer: &TrustedPeer) -> Vec<Candidate> {
            let nodes = lock(&self.peers);
            let mut found: Vec<&TsPeer> = nodes.iter().filter(|n| n.matches(peer)).collect();
            let identified = !found.is_empty();
            if !identified {
                found = nodes
                    .iter()
                    .filter(|n| n.online)
                    .take(MAX_GUESSES)
                    .collect();
            }
            found
                .into_iter()
                .flat_map(|ts| {
                    let ips = ts.ips.iter().flatten().map(|ip| ip.to_string());
                    // When guessing, addresses alone keep the list short.
                    let name = Some(ts.dns_name.trim_end_matches('.').to_string())
                        .filter(|n| identified && !n.is_empty());
                    ips.chain(name)
                })
                .map(|host| Candidate {
                    host,
                    port: peer.port,
                    path: ConnPath::Tailnet,
                })
                .collect()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn parses_status_and_matches_by_name() {
            let json = br#"{"Self":{},"Peer":{"nodekey:ab":{"HostName":"Phone",
                "DNSName":"phone.tail1234.ts.net.","TailscaleIPs":["100.101.1.2"],"Online":true}}}"#;
            let locator = TailscaleLocator {
                peers: Arc::new(Mutex::new(parse(json).unwrap())),
            };
            let mut peer = TrustedPeer {
                id: "x".into(),
                name: "phone".into(),
                fingerprint: String::new(),
                port: 47600,
                addresses: vec![],
                manual_addresses: vec![],
                last_sync: None,
                last_path: None,
                last_addr: None,
            };
            let hosts: Vec<_> = locator.locate(&peer).into_iter().map(|c| c.host).collect();
            assert_eq!(hosts, ["100.101.1.2", "phone.tail1234.ts.net"]);
            // Unrecognised: guess among online nodes, by IP only.
            peer.name = "other".into();
            let hosts: Vec<_> = locator.locate(&peer).into_iter().map(|c| c.host).collect();
            assert_eq!(hosts, ["100.101.1.2"]);
        }

        #[test]
        fn does_not_guess_offline_nodes() {
            let json = br#"{"Peer":{"k":{"HostName":"tv","TailscaleIPs":["100.101.9.9"],"Online":false}}}"#;
            let nodes = parse(json).unwrap();
            assert!(!nodes[0].online);
        }

        #[test]
        fn tolerates_logged_out_status() {
            assert!(parse(br#"{"Peer":null}"#).unwrap().is_empty());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_manual_addresses() {
        let p = |s| parse_host_port(s, 47600).unwrap();
        assert_eq!(p("10.0.0.1"), ("10.0.0.1".into(), 47600));
        assert_eq!(p("10.0.0.1:5"), ("10.0.0.1".into(), 5));
        assert_eq!(p("fd7a:115c:a1e0::1"), ("fd7a:115c:a1e0::1".into(), 47600));
        assert_eq!(p("[::1]:9"), ("::1".into(), 9));
        assert_eq!(
            p("laptop.tail1.ts.net"),
            ("laptop.tail1.ts.net".into(), 47600)
        );
        assert_eq!(p("laptop:12"), ("laptop".into(), 12));
        for bad in ["", "a b", "host:", "host:99999", "http://x"] {
            assert!(parse_host_port(bad, 1).is_err(), "{bad:?}");
        }
    }
}
