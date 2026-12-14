use mdns_sd::{ServiceDaemon, ServiceInfo};

pub const SERVICE: &str = "_roomcrow._tcp.local.";

pub fn hostname() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok())
        .map(|h| h.trim().to_lowercase())
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| "roomcrow".into())
}

/// Advertise the server so clients find it without typing an IP. Keep the daemon alive.
/// `pin` lets native clients trust the self-signed certificate on first contact.
pub fn advertise(port: u16, tls: bool, pin: Option<&str>) -> anyhow::Result<ServiceDaemon> {
    let daemon = ServiceDaemon::new()?;
    let host = hostname();
    let mut props = vec![("v", crate::VERSION), ("path", "/display"), ("tls", if tls { "1" } else { "0" })];
    if let Some(p) = pin {
        props.push(("pin", p));
    }
    let info = ServiceInfo::new(SERVICE, &format!("Roomcrow {host}"), &format!("{host}.local."), "", port, &props[..])?
        .enable_addr_auto();
    daemon.register(info)?;
    tracing::info!("mDNS yayını: {SERVICE} port {port}");
    Ok(daemon)
}
