//! Listen address and allowed networks (stored in the DB, applied at start), system info, backup, data retention.
use crate::{
    api::{bad, Admin, ApiError, R},
    branding::{events_keep_days, get},
    db::now,
    Shared,
};
use axum::{
    body::Body,
    extract::State,
    http::{header, StatusCode},
    response::Response,
    Json,
};
use ipnet::IpNet;
use serde_json::{json, Value};
use std::{
    net::{IpAddr, SocketAddr, TcpListener},
    path::PathBuf,
    sync::OnceLock,
    time::{Duration, Instant},
};

static STARTED: OnceLock<Instant> = OnceLock::new();

/// How the server is bound right now and where that came from.
pub struct NetInfo {
    pub bind: SocketAddr,
    /// "flag" (CLI or env), "db" or "default"
    pub source: &'static str,
    /// Set when the stored address failed to bind and the default was used instead.
    pub fell_back: Option<String>,
    pub allow_source: &'static str,
}

fn usable_ifaces() -> Vec<(String, IpAddr)> {
    if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| !i.is_loopback())
        .map(|i| (i.name.clone(), i.ip()))
        // fe80:: needs a scope id to bind; offering it would only produce a failing choice.
        .filter(|(_, ip)| !matches!(ip, IpAddr::V6(v6) if (v6.segments()[0] & 0xffc0) == 0xfe80))
        .collect()
}

/// Empty = default. Otherwise an IP that is on this machine (or 0.0.0.0, ::, loopback).
pub fn validate_bind(s: &str) -> R<Option<String>> {
    if s.is_empty() {
        return Ok(None);
    }
    let ip: IpAddr = s.parse().map_err(|_| bad("geçerli bir IP adresi girin"))?;
    if !ip.is_unspecified() && !ip.is_loopback() && !usable_ifaces().iter().any(|(_, i)| *i == ip) {
        return Err(bad("bu adres bu bilgisayarda yok"));
    }
    Ok(Some(ip.to_string()))
}

/// JSON text of valid CIDRs; empty string = built-in private ranges. Refuses a list that locks out the requester.
pub fn validate_allow(list: &[String], who: Option<IpAddr>) -> R<String> {
    if list.len() > 20 {
        return Err(bad("en fazla 20 ağ"));
    }
    let nets: Vec<IpNet> = list.iter().map(|s| s.trim().parse().map_err(|_| bad("geçersiz ağ (örnek: 192.168.1.0/24)"))).collect::<R<_>>()?;
    if let Some(ip) = who.map(crate::security::canonical) {
        if !nets.is_empty() && !nets.iter().any(|n| n.contains(&ip)) && !ip.is_loopback() {
            return Err(bad("liste kendi adresinizi dışarıda bırakıyor"));
        }
    }
    Ok(if nets.is_empty() { String::new() } else { serde_json::to_string(&nets.iter().map(ToString::to_string).collect::<Vec<_>>()).unwrap_or_default() })
}

/// Client networks: `--allow` wins, then the stored list, then the private ranges.
pub async fn resolve_allow(db: &sqlx::SqlitePool, cli: &[IpNet]) -> (Vec<IpNet>, &'static str) {
    if !cli.is_empty() {
        return (cli.to_vec(), "flag");
    }
    let stored = get(db, "allow_nets").await.ok().flatten().and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
        .and_then(|l| l.iter().map(|s| s.parse::<IpNet>().ok()).collect::<Option<Vec<_>>>())
        .filter(|v| !v.is_empty());
    match stored {
        // Loopback always stays allowed so a stored list cannot lock out the local machine.
        Some(mut v) => {
            v.extend(["127.0.0.0/8".parse::<IpNet>().unwrap(), "::1/128".parse().unwrap()]);
            (v, "db")
        }
        None => (crate::security::default_allow(), "default"),
    }
}

/// Opens the listening socket. A flag (`--bind`, ROOMCROW_BIND) wins over the stored address; a stored
/// address that cannot be bound falls back to the default so a bad setting never locks the panel out.
pub async fn open_listener(db: &sqlx::SqlitePool, bind: Option<IpAddr>, tls: bool, port: u16) -> anyhow::Result<(TcpListener, NetInfo)> {
    let default: IpAddr = if tls { [0, 0, 0, 0].into() } else { [127, 0, 0, 1].into() };
    let stored = get(db, "listen_addr").await.ok().flatten().and_then(|s| s.parse::<IpAddr>().ok());
    let (ip, source) = match (bind, stored) {
        (Some(ip), _) => (ip, "flag"),
        (None, Some(ip)) => (ip, "db"),
        _ => (default, "default"),
    };
    // Without TLS only a proxy on this machine may connect; never expose cleartext to the LAN.
    if !tls && !ip.is_loopback() {
        if source == "flag" {
            anyhow::bail!("--no-tls yalnız 127.0.0.1 / ::1 adresinde dinleyebilir");
        }
        tracing::warn!("TLS kapalıyken kayıtlı dinleme adresi ({ip}) yok sayıldı");
        return open_listener_at(default, default, port, "default", Some(format!("{ip}: TLS kapalı"))).await;
    }
    open_listener_at(ip, default, port, source, None).await
}

async fn open_listener_at(ip: IpAddr, default: IpAddr, port: u16, source: &'static str, mut fell: Option<String>) -> anyhow::Result<(TcpListener, NetInfo)> {
    let try_bind = |ip: IpAddr| -> std::io::Result<TcpListener> {
        let l = TcpListener::bind(SocketAddr::new(ip, port))?;
        l.set_nonblocking(true)?;
        Ok(l)
    };
    let (l, src, ip) = match try_bind(ip) {
        Ok(l) => (l, source, ip),
        Err(e) if source == "db" => {
            tracing::warn!("Kayıtlı dinleme adresi {ip} açılamadı ({e}); varsayılana dönülüyor");
            fell = Some(format!("{ip}: {e}"));
            (try_bind(default)?, "default", default)
        }
        Err(e) => return Err(e.into()),
    };
    Ok((l, NetInfo { bind: SocketAddr::new(ip, port), source: src, fell_back: fell, allow_source: "default" }))
}

pub fn mark_started() {
    let _ = STARTED.set(Instant::now());
}

pub async fn network(a: Admin, State(st): State<Shared>) -> R<Json<Value>> {
    owner_only(&a)?;
    let ifaces: Vec<Value> = usable_ifaces().into_iter().map(|(name, ip)| json!({ "name": name, "ip": ip.to_string(), "v6": ip.is_ipv6() })).collect();
    Ok(Json(json!({
        "interfaces": ifaces,
        "bind": st.net.bind.to_string(),
        "bind_ip": st.net.bind.ip().to_string(),
        "port": st.net.bind.port(),
        "source": st.net.source,
        "fell_back": st.net.fell_back,
        "configured": get(&st.db, "listen_addr").await?.unwrap_or_default(),
        "tls": st.tls,
        "allow": st.allow.iter().map(ToString::to_string).collect::<Vec<_>>(),
        "allow_source": st.net.allow_source,
        "allow_default": crate::security::default_allow().iter().map(ToString::to_string).collect::<Vec<_>>(),
    })))
}

/// Defence in depth next to the rbac middleware: system data is for owners and administrators only.
fn owner_only(a: &Admin) -> R<()> {
    if matches!(a.role.as_str(), "owner" | "admin") { Ok(()) } else { Err(ApiError(StatusCode::FORBIDDEN, "bu işlem için yetkiniz yok")) }
}

fn file_size(p: PathBuf) -> u64 {
    std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

pub async fn info(a: Admin, State(st): State<Shared>) -> R<Json<Value>> {
    owner_only(&a)?;
    let db = st.data_dir.join("roomcrow.db");
    let size = file_size(db.clone()) + file_size(st.data_dir.join("roomcrow.db-wal"));
    let count = |t: &'static str| {
        let db = st.db.clone();
        async move { sqlx::query_scalar::<_, i64>(&format!("SELECT COUNT(*) FROM {t}")).fetch_one(&db).await }
    };
    Ok(Json(json!({
        "version": crate::VERSION,
        "data_dir": std::fs::canonicalize(&st.data_dir).unwrap_or(st.data_dir.clone()).to_string_lossy().trim_start_matches(r"\\?\"),
        "uptime": STARTED.get().map_or(0, |s| s.elapsed().as_secs()),
        "db_bytes": size,
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "debug_build": cfg!(debug_assertions),
        "counts": { "rooms": count("rooms").await?, "events": count("events").await?, "devices": count("devices").await?, "users": count("users").await? },
    })))
}

/// SQLite snapshot (VACUUM INTO a temp file in the data folder, streamed, then removed). Holds password hashes: settings permission.
pub async fn backup(a: Admin, State(st): State<Shared>) -> R<Response> {
    owner_only(&a)?;
    // Leftovers of an interrupted download.
    if let Ok(rd) = std::fs::read_dir(&st.data_dir) {
        for e in rd.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("backup-") && e.file_name().to_string_lossy().ends_with(".tmp")) {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let tmp = st.data_dir.join(format!("backup-{}.tmp", crate::db::random_token()[..12].to_string()));
    sqlx::query("VACUUM INTO ?").bind(tmp.to_string_lossy().to_string()).execute(&st.db).await?;
    let file = tokio::fs::File::open(&tmp).await.map_err(|_| ApiError(StatusCode::INTERNAL_SERVER_ERROR, "yedek okunamadı"))?;
    let len = file.metadata().await.map(|m| m.len()).unwrap_or(0);
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    a.log(&st, "system.backup", None, json!({ "bytes": len })).await;
    let stream = futures_util::stream::unfold(Some((file, tmp)), |s| async move {
        use tokio::io::AsyncReadExt;
        let (mut f, p) = s?;
        let mut buf = vec![0u8; 64 * 1024];
        match f.read(&mut buf).await {
            Ok(n) if n > 0 => {
                buf.truncate(n);
                Some((Ok::<_, std::io::Error>(buf), Some((f, p))))
            }
            _ => {
                drop(f);
                let _ = std::fs::remove_file(&p);
                None
            }
        }
    });
    Ok(Response::builder()
        .header(header::CONTENT_TYPE, "application/vnd.sqlite3")
        .header(header::CONTENT_DISPOSITION, format!("attachment; filename=\"roomcrow-{stamp}.db\""))
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::CONTENT_LENGTH, len)
        .body(Body::from_stream(stream))
        .map_err(|_| ApiError(StatusCode::INTERNAL_SERVER_ERROR, "yedek hazırlanamadı"))?)
}

/// Deletes meetings older than the retention setting, every 6 hours (off by default).
pub fn spawn(st: Shared) {
    tokio::spawn(async move {
        loop {
            let days = events_keep_days(&st.db).await;
            if days > 0 {
                match sqlx::query("DELETE FROM events WHERE ends_at < ?").bind(now() - days * 86400).execute(&st.db).await {
                    Ok(r) if r.rows_affected() > 0 => {
                        crate::audit::record(&st, "sistem", None, "events.prune", None, json!({ "deleted": r.rows_affected(), "days": days })).await
                    }
                    _ => {}
                }
            }
            tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
        }
    });
}
