//! Interface addresses and how to classify them.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use serde::{Deserialize, Serialize};

/// How a connection reached the peer.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnPath {
    Lan,
    Tailnet,
    Manual,
}

impl std::fmt::Display for ConnPath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Lan => "LAN",
            Self::Tailnet => "Tailnet",
            Self::Manual => "Manual",
        })
    }
}

/// True for Tailscale addresses: 100.64.0.0/10 or fd7a:115c:a1e0::/48.
pub fn is_tailnet(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            a == 100 && (64..128).contains(&b)
        }
        IpAddr::V6(v6) => v6.segments()[..3] == [0xfd7a, 0x115c, 0xa1e0],
    }
}

/// An address worth telling a peer about.
fn is_shareable(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => !v4.is_loopback() && !v4.is_unspecified() && !v4.is_link_local(),
        // Link-local IPv6 needs a scope id that only makes sense locally.
        IpAddr::V6(v6) => !v6.is_loopback() && !v6.is_unspecified() && !v6.is_unicast_link_local(),
    }
}

/// Current addresses of this device on all interfaces, including VPN
/// interfaces such as Tailscale's `tun0` on Android.
///
/// Loopback is only included when asked for (testing two instances on one
/// machine) or when there is nothing else.
pub fn local_ips(include_loopback: bool) -> Vec<IpAddr> {
    let mut ips: Vec<IpAddr> = match if_addrs::get_if_addrs() {
        Ok(ifs) => ifs
            .into_iter()
            .map(|i| i.ip())
            .filter(|ip| is_shareable(*ip))
            .collect(),
        Err(e) => {
            tracing::warn!("cannot list network interfaces: {e}");
            Vec::new()
        }
    };
    // IPv4 first: it is the most likely to work on a home network.
    ips.sort_by_key(|ip| (ip.is_ipv6(), is_tailnet(*ip), *ip));
    ips.dedup();
    if include_loopback || ips.is_empty() {
        ips.push(IpAddr::V4(Ipv4Addr::LOCALHOST));
    }
    if include_loopback {
        ips.push(IpAddr::V6(Ipv6Addr::LOCALHOST));
    }
    ips
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_tailnet_ranges() {
        for yes in [
            "100.64.0.1",
            "100.127.255.254",
            "fd7a:115c:a1e0::1",
            "::ffff:100.100.1.1",
        ] {
            assert!(is_tailnet(yes.parse().unwrap()), "{yes}");
        }
        for no in [
            "100.63.255.255",
            "100.128.0.1",
            "192.168.1.5",
            "fd7a:115c:a1e1::1",
            "::1",
        ] {
            assert!(!is_tailnet(no.parse().unwrap()), "{no}");
        }
    }
}
