mod agent;
mod api;
mod audit;
mod branding;
mod db;
mod discovery;
mod integrations;
mod look;
mod security;
mod presets;
mod service;
mod system;
mod tls;
mod users;
mod web;
mod ws;

use axum::extract::DefaultBodyLimit;
use clap::Parser;
use ipnet::IpNet;
use std::{
    future::Future,
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Parser, Clone)]
#[command(version, about = "Roomcrow server — on-premise meeting room displays")]
pub struct Args {
    /// HTTPS port for the panel, API and WebSocket hub
    #[arg(long, default_value_t = 8787, env = "ROOMCROW_PORT")]
    pub port: u16,
    /// Folder for the database, TLS key and logs
    #[arg(long, default_value = ".", env = "ROOMCROW_DATA")]
    pub data_dir: PathBuf,
    /// Do not advertise the server on the LAN via mDNS
    #[arg(long)]
    pub no_mdns: bool,
    /// Serve plain HTTP on 127.0.0.1 only, for a TLS-terminating reverse proxy on the same machine
    #[arg(long)]
    pub no_tls: bool,
    /// PEM certificate (e.g. from your company CA) instead of the self-signed one
    #[arg(long, requires = "tls_key")]
    pub tls_cert: Option<PathBuf>,
    /// PEM private key for --tls-cert
    #[arg(long, requires = "tls_cert")]
    pub tls_key: Option<PathBuf>,
    /// Address to listen on (default: all interfaces with TLS, 127.0.0.1 without). Overrides the Settings page.
    #[arg(long, env = "ROOMCROW_BIND")]
    pub bind: Option<std::net::IpAddr>,
    /// Client network allowed to connect, repeatable (default: private and link-local ranges)
    #[arg(long = "allow", value_name = "CIDR")]
    pub allow: Vec<IpNet>,
    /// Log filter: error, warn, info or debug
    #[arg(long, default_value = "info", env = "ROOMCROW_LOG")]
    pub log: String,
    /// Install and start as a Windows service or systemd unit (needs admin/root)
    #[arg(long, conflicts_with = "uninstall")]
    pub install: bool,
    /// Stop and remove the service (data is kept)
    #[arg(long)]
    pub uninstall: bool,
    /// After --install, open the panel in the browser (Windows)
    #[arg(long, hide = true)]
    pub open: bool,
    /// Forgot the panel password: set a new random one for USER (default: the first owner) and print it.
    /// Run it on the server machine; it needs access to the data folder, nothing else.
    #[arg(long, value_name = "USER", num_args = 0..=1, default_missing_value = "", conflicts_with_all = ["install", "uninstall"])]
    pub reset_password: Option<String>,
    /// Run as a door SCREEN (Linux/Windows PC), not a server: open SERVER's door page in a kiosk browser and
    /// take remote commands (reboot, volume, brightness, screenshot, restart, exit kiosk) from the panel
    #[arg(long, value_name = "SERVER", conflicts_with_all = ["install", "uninstall", "reset_password"])]
    pub screen: Option<String>,
    /// With --screen: the server's certificate fingerprint (panel: Settings > Network). Needed on the first run.
    #[arg(long, requires = "screen")]
    pub pin: Option<String>,
    /// With --screen: start the screen at every login (Scheduled Task on Windows, XDG autostart on Linux)
    #[arg(long, requires = "screen")]
    pub autostart: bool,
    /// Internal: started by the Windows service manager
    #[arg(long, hide = true)]
    pub service: bool,
}

pub struct AppState {
    pub db: sqlx::SqlitePool,
    pub hub: ws::Hub,
    pub data_dir: PathBuf,
    /// Present until the first admin password is set. Shown on the console and in
    /// `<data>/setup-code.txt`, so only someone with access to the server can claim the panel.
    pub setup_code: Mutex<Option<String>>,
    pub http: reqwest::Client,
    /// Last good Open-Meteo reading; None when not configured or unreachable for long.
    pub weather: Mutex<Option<branding::Weather>>,
    pub tls: bool,
    /// SPKI pin of the self-signed certificate, for clients to trust it.
    pub pin: Option<String>,
    pub allow: Vec<IpNet>,
    pub net: system::NetInfo,
    pub limiter: security::Limiter,
}
pub type Shared = Arc<AppState>;

fn main() -> anyhow::Result<()> {
    // Everything this process creates (DB, TLS key, setup code, log) is owner-only.
    #[cfg(unix)]
    unsafe {
        libc::umask(0o077);
    }
    // Double-clicked on Windows (no arguments): install and open the panel.
    #[cfg(windows)]
    if std::env::args_os().len() == 1 && !service::is_installed() {
        let r = service::guided();
        if let Err(e) = &r {
            eprintln!("{e:#}");
            let _ = std::io::stdin().read_line(&mut String::new());
        }
        return r;
    }
    let args = Args::parse();
    if let Some(server) = &args.screen {
        return agent::main(server, args.pin.as_deref(), args.autostart);
    }
    if args.install {
        return service::install(&args);
    }
    if args.uninstall {
        return service::uninstall();
    }
    #[cfg(windows)]
    if args.service {
        return service::run_windows();
    }
    if let Some(user) = &args.reset_password {
        return tokio::runtime::Runtime::new()?.block_on(users::reset_cli(&args.data_dir, user));
    }
    init_logging(&args, false)?;
    tokio::runtime::Runtime::new()?.block_on(serve(args, shutdown_signal()))
}

/// Console (or journald) normally; a file in the data folder for the Windows service.
pub fn init_logging(args: &Args, to_file: bool) -> anyhow::Result<()> {
    let filter = tracing_subscriber::EnvFilter::try_new(&args.log).unwrap_or_else(|_| "info".into());
    let builder = tracing_subscriber::fmt().with_env_filter(filter);
    if to_file {
        std::fs::create_dir_all(&args.data_dir)?;
        let path = args.data_dir.join("roomcrow.log");
        // shortcut: one 10 MB rollover at start; use a rotating appender if logs grow faster.
        if std::fs::metadata(&path).is_ok_and(|m| m.len() > 10 << 20) {
            let _ = std::fs::rename(&path, args.data_dir.join("roomcrow.log.1"));
        }
        let file = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
        builder.with_ansi(false).with_writer(Mutex::new(file)).init();
    } else {
        builder.init();
    }
    Ok(())
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("SIGTERM handler");
        tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = term.recv() => {} }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}

pub async fn serve(args: Args, shutdown: impl Future<Output = ()> + Send + 'static) -> anyhow::Result<()> {
    // ring keeps the build free of cmake/NASM on Windows and cross targets.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    std::fs::create_dir_all(&args.data_dir)?;
    let db = db::open(&args.data_dir).await?;

    let has_admin: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users)").fetch_one(&db).await?;
    let setup_code = (!has_admin).then(|| db::random_token()[..8].to_uppercase());
    if let Some(code) = &setup_code {
        let file = args.data_dir.join("setup-code.txt");
        tls::write_private(&file, format!("{code}\n").as_bytes())?;
        println!("\n  İlk kurulum kodu: {code}\n  Yönetim panelinde yönetici şifresi oluştururken bu kod istenir.\n");
        tracing::warn!("Kurulum bekleniyor. Kurulum kodu: {}", file.display());
    }

    let tls = if args.no_tls { None } else { Some(tls::load(args.tls_cert.as_deref(), args.tls_key.as_deref(), &args.data_dir)?) };
    let pin = tls.as_ref().and_then(|t| t.pin.clone());
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent(concat!("Roomcrow/", env!("CARGO_PKG_VERSION")))
        .build()?;
    let (listener, net) = system::open_listener(&db, args.bind, tls.is_some(), args.port).await?;
    let (allow, allow_source) = system::resolve_allow(&db, &args.allow).await;
    let net = system::NetInfo { allow_source, ..net };
    system::mark_started();
    let st: Shared = Arc::new(AppState {
        db,
        hub: ws::Hub::new(),
        data_dir: args.data_dir.clone(),
        setup_code: Mutex::new(setup_code),
        http,
        weather: Mutex::new(None),
        tls: tls.is_some(),
        pin: pin.clone(),
        allow,
        net,
        limiter: security::Limiter::default(),
    });
    branding::spawn_weather(st.clone());
    audit::spawn_prune(st.clone());
    integrations::spawn(st.clone());
    system::spawn(st.clone());
    if let Some(why) = &st.net.fell_back {
        tracing::warn!("Kayıtlı dinleme adresi kullanılamadı, varsayılan açıldı: {why}");
        audit::record(&st, "sistem", None, "server.bind_fallback", None, serde_json::json!({ "reason": why, "bind": st.net.bind.to_string() })).await;
    }

    let _mdns = if args.no_mdns {
        None
    } else {
        discovery::advertise(args.port, tls.is_some(), pin.as_deref()).map_err(|e| tracing::warn!("mDNS kapalı: {e}")).ok()
    };

    // Outermost first: refuse foreign networks before anything else runs.
    let app = api::router(st.clone())
        .fallback(web::static_handler)
        .layer(axum::middleware::from_fn_with_state(st.clone(), users::rbac))
        .layer(axum::middleware::from_fn_with_state(st.clone(), security::headers))
        .layer(tower_http::timeout::TimeoutLayer::with_status_code(axum::http::StatusCode::REQUEST_TIMEOUT, Duration::from_secs(30)))
        .layer(DefaultBodyLimit::max(1 << 20))
        .layer(axum::middleware::from_fn_with_state(st.clone(), security::allowlist))
        .into_make_service_with_connect_info::<SocketAddr>();

    let addr = st.net.bind;
    let nets: Vec<String> = st.allow.iter().map(ToString::to_string).collect();
    audit::record(&st, "sistem", None, "server.start", None, serde_json::json!({ "version": VERSION, "tls": st.tls, "allow": nets, "bind": addr.to_string(), "bind_source": st.net.source }))
        .await;
    tracing::info!("İzinli ağlar: {}", nets.join(", "));

    match tls {
        Some(t) => {
            if let Some(p) = &pin {
                tracing::info!("Kendinden imzalı sertifika, SPKI pin: {p}");
            }
            let config = axum_server::tls_rustls::RustlsConfig::from_pem(t.cert_pem, t.key_pem).await?;
            let handle = axum_server::Handle::new();
            let h = handle.clone();
            tokio::spawn(async move {
                shutdown.await;
                h.graceful_shutdown(Some(Duration::from_secs(5)));
            });
            tracing::info!("Roomcrow {VERSION} dinliyor: https://{addr}");
            axum_server::from_tcp_rustls(listener, config).handle(handle).serve(app).await?;
        }
        None => {
            tracing::warn!(
                "TLS kapalı: yalnız 127.0.0.1 dinleniyor. Aynı makinedeki TLS sonlandıran ters vekil içindir; \
                 izin listesi ve hız sınırı vekilin adresini görür."
            );
            let listener = tokio::net::TcpListener::from_std(listener)?;
            tracing::info!("Roomcrow {VERSION} dinliyor: http://{addr}");
            axum::serve(listener, app).with_graceful_shutdown(shutdown).await?;
        }
    }
    audit::record(&st, "sistem", None, "server.stop", None, serde_json::Value::Null).await;
    Ok(())
}
