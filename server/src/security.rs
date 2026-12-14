//! Network-level defences: source-address allowlist, per-IP rate limits, response headers.
use crate::Shared;
use axum::{
    extract::{ConnectInfo, Request, State},
    http::{header, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use ipnet::IpNet;
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::Mutex,
    time::{Duration, Instant},
};

/// Private and link-local ranges: a LAN server has no business answering anyone else.
pub fn default_allow() -> Vec<IpNet> {
    ["127.0.0.0/8", "10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "169.254.0.0/16", "::1/128", "fc00::/7", "fe80::/10"]
        .iter()
        .map(|s| s.parse().expect("static CIDR"))
        .collect()
}

/// IPv4 clients on a dual-stack socket arrive as ::ffff:a.b.c.d.
pub fn canonical(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(ip),
        v4 => v4,
    }
}

pub async fn allowlist(State(st): State<Shared>, ConnectInfo(addr): ConnectInfo<SocketAddr>, req: Request, next: Next) -> Response {
    let ip = canonical(addr.ip());
    if st.allow.iter().any(|n| n.contains(&ip)) {
        return next.run(req).await;
    }
    // Log each outsider at most once per 10 minutes so a scan cannot flood the audit log.
    if st.limiter.hit(ip, "blocked-log", 1, Duration::from_secs(600)) {
        crate::audit::record(&st, "anon", Some(ip), "security.blocked", None, serde_json::json!({ "path": req.uri().path() })).await;
    }
    StatusCode::FORBIDDEN.into_response()
}

/// Fixed-window counters per (ip, bucket).
#[derive(Default)]
pub struct Limiter(Mutex<HashMap<(IpAddr, &'static str), (Instant, u32, Duration)>>);

impl Limiter {
    /// True while `ip` has made at most `max` calls to `bucket` in the current `window`.
    pub fn hit(&self, ip: IpAddr, bucket: &'static str, max: u32, window: Duration) -> bool {
        // One IPv6 host can use a whole /64, so it counts as one client.
        let ip = match ip {
            IpAddr::V6(v6) if v6.to_ipv4_mapped().is_none() => {
                let s = v6.segments();
                IpAddr::V6(std::net::Ipv6Addr::new(s[0], s[1], s[2], s[3], 0, 0, 0, 0))
            }
            IpAddr::V6(v6) => IpAddr::V4(v6.to_ipv4_mapped().unwrap()),
            v4 => v4,
        };
        let mut m = self.0.lock().unwrap();
        // Only finished windows are dropped: a live counter is never forgotten, so flooding the
        // map cannot reset anyone's limit.
        // shortcut: the map grows with distinct clients (/64 on IPv6) inside one window; fine on
        // allowlisted private networks, add a global cap if exposed more widely.
        if m.len() > 10_000 {
            m.retain(|_, (t, _, w)| t.elapsed() < *w);
        }
        let e = m.entry((ip, bucket)).or_insert((Instant::now(), 0, window));
        if e.0.elapsed() > window {
            *e = (Instant::now(), 0, window);
        }
        e.1 = e.1.saturating_add(1);
        e.1 <= max
    }
}

/// Browser hardening on every response. Handlers that set their own CSP (the logo) keep it.
pub async fn headers(State(st): State<Shared>, req: Request, next: Next) -> Response {
    // Host is attacker-controlled: only a plain host[:port] may reach the CSP.
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .filter(|h| !h.is_empty() && h.len() <= 255 && h.chars().all(|c| c.is_ascii_alphanumeric() || ".-:[]".contains(c)))
        .unwrap_or("")
        .to_string();
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    let ws = if st.tls { "wss" } else { "ws" };
    let connect = if host.is_empty() { String::new() } else { format!(" {ws}://{host}") };
    let csp = format!(
        "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; \
         connect-src 'self'{connect}; frame-ancestors 'none'; base-uri 'none'; form-action 'self'; object-src 'none'"
    );
    if let Ok(v) = HeaderValue::from_str(&csp) {
        h.entry(header::CONTENT_SECURITY_POLICY).or_insert(v);
    }
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    h.insert("permissions-policy", HeaderValue::from_static("camera=(), microphone=(), geolocation=(), payment=()"));
    h.insert("cross-origin-opener-policy", HeaderValue::from_static("same-origin"));
    // HSTS only with a CA-issued certificate: on a self-signed one it would remove the click-through.
    if st.tls && st.pin.is_none() {
        h.insert(header::STRICT_TRANSPORT_SECURITY, HeaderValue::from_static("max-age=31536000"));
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lan_allowed_internet_refused() {
        let allow = default_allow();
        let ok = |s: &str| allow.iter().any(|n| n.contains(&canonical(s.parse().unwrap())));
        assert!(ok("192.168.1.20"));
        assert!(ok("10.4.0.9"));
        assert!(ok("::ffff:172.20.1.1"));
        assert!(ok("fe80::1"));
        assert!(!ok("8.8.8.8"));
        assert!(!ok("172.32.0.1"));
        assert!(!ok("2001:4860::8888"));
    }

    #[test]
    fn limiter_counts_per_ip_and_bucket() {
        let l = Limiter::default();
        let a: IpAddr = "10.0.0.1".parse().unwrap();
        let b: IpAddr = "10.0.0.2".parse().unwrap();
        let w = Duration::from_secs(60);
        assert!(l.hit(a, "login", 2, w) && l.hit(a, "login", 2, w));
        assert!(!l.hit(a, "login", 2, w));
        assert!(l.hit(b, "login", 2, w));
        assert!(l.hit(a, "register", 2, w));
        // Addresses in one IPv6 /64 share a limit.
        let (x, y): (IpAddr, IpAddr) = ("fd00::1".parse().unwrap(), "fd00::2".parse().unwrap());
        assert!(l.hit(x, "login", 1, w) && !l.hit(y, "login", 1, w));
    }
}
