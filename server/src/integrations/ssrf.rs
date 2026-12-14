//! Outbound request guard (webhooks, calendar feeds): the host is resolved here, every address is
//! checked, and the connection is pinned to the vetted addresses so DNS cannot change in between.
use crate::Shared;
use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    time::Duration,
};

fn v4_blocked(a: Ipv4Addr) -> bool {
    a.is_loopback() || a.is_link_local() || a.is_unspecified() || a.is_multicast() || a.is_broadcast() || a.octets()[0] == 0
}

/// Loopback, link-local (cloud metadata 169.254.169.254), unspecified, multicast, broadcast.
/// With `private` false the LAN ranges (RFC 1918, ULA, CGNAT) are refused too.
pub fn blocked(ip: IpAddr, allow_private: bool) -> bool {
    match ip {
        IpAddr::V4(a) => v4_blocked(a) || (!allow_private && (a.is_private() || (a.octets()[0] == 100 && (64..128).contains(&a.octets()[1])))),
        IpAddr::V6(a) => {
            if let Some(m) = a.to_ipv4_mapped() {
                return blocked(IpAddr::V4(m), allow_private);
            }
            let seg0 = a.segments()[0];
            a.is_loopback() || a.is_unspecified() || a.is_multicast() || (seg0 & 0xffc0) == 0xfe80 || (!allow_private && (seg0 & 0xfe00) == 0xfc00)
                || a == Ipv6Addr::LOCALHOST
        }
    }
}

/// A client that talks only to the checked addresses of `url`'s host and never follows redirects.
pub async fn client(st: &Shared, url: &str, timeout: Duration) -> Result<(reqwest::Client, reqwest::Url), &'static str> {
    let u = reqwest::Url::parse(url).map_err(|_| "adres geçersiz")?;
    if !matches!(u.scheme(), "http" | "https") {
        return Err("adres geçersiz");
    }
    let host = u.host_str().ok_or("adres geçersiz")?.to_string();
    let port = u.port_or_known_default().unwrap_or(443);
    let allow_private = super::cfg_get::<Option<bool>>(st, "allow_private").await.unwrap_or(true);
    let addrs: Vec<SocketAddr> = tokio::time::timeout(Duration::from_secs(5), tokio::net::lookup_host((host.as_str(), port)))
        .await
        .map_err(|_| "bağlanılamadı")?
        .map_err(|_| "bağlanılamadı")?
        .collect();
    if addrs.is_empty() || addrs.iter().any(|a| blocked(a.ip(), allow_private)) {
        return Err("bu adrese izin verilmiyor");
    }
    let c = reqwest::Client::builder()
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(concat!("Roomcrow/", env!("CARGO_PKG_VERSION")))
        .resolve_to_addrs(&host, &addrs)
        .build()
        .map_err(|_| "bağlanılamadı")?;
    Ok((c, u))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(s: &str, p: bool) -> bool {
        blocked(s.parse().unwrap(), p)
    }

    #[test]
    fn filter() {
        for s in ["127.0.0.1", "169.254.169.254", "0.0.0.0", "224.0.0.1", "255.255.255.255", "::1", "::", "fe80::1", "ff02::1", "::ffff:127.0.0.1", "::ffff:169.254.169.254"] {
            assert!(b(s, true), "{s}");
        }
        for s in ["192.168.1.10", "10.0.0.5", "172.16.3.4", "8.8.8.8", "2606:4700::1", "::ffff:192.168.1.1"] {
            assert!(!b(s, true), "{s}");
        }
        for s in ["192.168.1.10", "10.0.0.5", "fd00::1", "::ffff:10.1.1.1"] {
            assert!(b(s, false), "{s}");
        }
        assert!(!b("8.8.8.8", false));
    }
}
