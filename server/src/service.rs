//! `--install` / `--uninstall`: a Windows service or a hardened systemd unit.
//! The binary is copied to a system location first, so the service never runs a file
//! that an ordinary user can overwrite.
use crate::Args;
use std::{ffi::OsString, path::Path, process::Command};

/// Flags the service should start with, taken from the install command line.
/// `tls` is where the service will find the supplied certificate and key.
fn service_args(args: &Args, data_dir: &Path, tls: Option<(OsString, OsString)>) -> Vec<OsString> {
    let mut v: Vec<OsString> = vec!["--port".into(), args.port.to_string().into(), "--data-dir".into(), data_dir.into()];
    for n in &args.allow {
        v.push("--allow".into());
        v.push(n.to_string().into());
    }
    if args.no_mdns {
        v.push("--no-mdns".into());
    }
    if args.no_tls {
        v.push("--no-tls".into());
    }
    if let Some((c, k)) = tls {
        v.extend(["--tls-cert".into(), c, "--tls-key".into(), k]);
    }
    v.extend(["--log".into(), args.log.clone().into()]);
    v
}

fn run(cmd: &str, args: &[&str]) -> anyhow::Result<()> {
    let st = Command::new(cmd).args(args).status()?;
    anyhow::ensure!(st.success(), "{cmd} {} başarısız ({st})", args.join(" "));
    Ok(())
}

// ---------------- Linux / systemd ----------------

#[cfg(unix)]
const UNIT: &str = "/etc/systemd/system/roomcrow.service";
#[cfg(unix)]
const BIN: &str = "/usr/local/bin/roomcrow";

#[cfg(unix)]
pub fn install(args: &Args) -> anyhow::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let exe = std::env::current_exe()?;
    if exe != Path::new(BIN) {
        std::fs::copy(&exe, BIN).map_err(|e| anyhow::anyhow!("{BIN} yazılamadı ({e}). sudo ile çalıştırın."))?;
        std::fs::set_permissions(BIN, std::fs::Permissions::from_mode(0o755))?;
    }
    let data = Path::new("/var/lib/roomcrow");
    // A supplied key is usually root-only; systemd hands the unprivileged service a copy (%d).
    let mut creds = String::new();
    // Copies live in a root-only folder, so nobody can swap them before the next restart.
    let tls = match (&args.tls_cert, &args.tls_key) {
        (Some(c), Some(k)) => {
            let etc = Path::new("/etc/roomcrow");
            std::fs::create_dir_all(etc)?;
            std::fs::set_permissions(etc, std::fs::Permissions::from_mode(0o700))?;
            for (name, p) in [("tls.crt", c), ("tls.key", k)] {
                let dst = etc.join(name);
                crate::tls::write_private(&dst, &std::fs::read(p)?)?;
                creds += &format!("LoadCredential={name}:{}\n", dst.display());
            }
            Some(("%d/tls.crt".into(), "%d/tls.key".into()))
        }
        _ => None,
    };
    let mut exec = BIN.to_string();
    for a in service_args(args, data, tls) {
        exec += " ";
        exec += &unit_safe(&a.to_string_lossy())?;
    }
    let unit = format!(
        "[Unit]
Description=Roomcrow server
After=network-online.target
Wants=network-online.target

[Service]
ExecStart={exec}
Restart=on-failure
RestartSec=3
# Unprivileged throwaway user; state lives in /var/lib/roomcrow (mode 0700).
DynamicUser=yes
StateDirectory=roomcrow
StateDirectoryMode=0700
UMask=0077
{creds}NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
PrivateDevices=yes
ProtectKernelTunables=yes
ProtectKernelModules=yes
ProtectKernelLogs=yes
ProtectControlGroups=yes
ProtectClock=yes
ProtectHostname=yes
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX AF_NETLINK
RestrictNamespaces=yes
RestrictRealtime=yes
RestrictSUIDSGID=yes
LockPersonality=yes
MemoryDenyWriteExecute=yes
SystemCallArchitectures=native
SystemCallFilter=@system-service
CapabilityBoundingSet=
AmbientCapabilities=

[Install]
WantedBy=multi-user.target
"
    );
    std::fs::write(UNIT, unit).map_err(|e| anyhow::anyhow!("{UNIT} yazılamadı ({e}). sudo ile çalıştırın."))?;
    run("systemctl", &["daemon-reload"])?;
    run("systemctl", &["enable", "--now", "roomcrow"])?;
    println!(
        "Roomcrow kuruldu ve başlatıldı.
  Panel:          https://<bu-sunucu>:{port}
  Kurulum kodu:   sudo cat /var/lib/roomcrow/setup-code.txt
  Günlük:         journalctl -u roomcrow -f
  Güvenlik duvarı (ufw kullanıyorsanız): sudo ufw allow from 192.168.0.0/16 to any port {port} proto tcp
                                         sudo ufw allow from 192.168.0.0/16 to any port 5353 proto udp",
        port = args.port
    );
    Ok(())
}

#[cfg(unix)]
pub fn uninstall() -> anyhow::Result<()> {
    let _ = run("systemctl", &["disable", "--now", "roomcrow"]);
    match std::fs::remove_file(UNIT) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => anyhow::bail!("{UNIT} silinemedi ({e}). sudo ile çalıştırın."),
    }
    run("systemctl", &["daemon-reload"])?;
    let _ = std::fs::remove_file(BIN);
    println!("Roomcrow servisi kaldırıldı. Veriler korunuyor: /var/lib/private/roomcrow");
    Ok(())
}

/// Values go into a root-owned unit file: allow only characters with no meaning to systemd
/// (no whitespace, quotes, `$`, `;`, newlines). `%` is allowed only as the credentials specifier.
#[cfg(unix)]
fn unit_safe(s: &str) -> anyhow::Result<String> {
    let ok = s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:,=+@".contains(c)) || matches!(s, "%d/tls.crt" | "%d/tls.key");
    anyhow::ensure!(ok, "desteklenmeyen karakter içeren değer: {s:?} (boşluk, tırnak, $ ve % kullanmayın)");
    Ok(s.to_string())
}

// ---------------- Windows service ----------------

#[cfg(windows)]
mod win {
    use super::*;
    use std::time::Duration;
    use windows_service::{
        define_windows_service, service::*, service_control_handler::{self, ServiceControlHandlerResult},
        service_dispatcher, service_manager::{ServiceManager, ServiceManagerAccess},
    };

    pub const NAME: &str = "Roomcrow";
    const DIR: &str = r"C:\Program Files\Roomcrow";
    const DATA: &str = r"C:\ProgramData\Roomcrow";

    define_windows_service!(ffi_main, service_main);

    pub fn dispatch() -> anyhow::Result<()> {
        service_dispatcher::start(NAME, ffi_main)?;
        Ok(())
    }

    fn service_main(_: Vec<OsString>) {
        if let Err(e) = run_service() {
            tracing::error!("servis hatası: {e:#}");
        }
    }

    fn run_service() -> anyhow::Result<()> {
        // The SCM passes the install-time flags on our command line.
        let args = <crate::Args as clap::Parser>::parse();
        crate::init_logging(&args, true)?;
        let stop = std::sync::Arc::new(tokio::sync::Notify::new());
        let s2 = stop.clone();
        let status = service_control_handler::register(NAME, move |c| match c {
            ServiceControl::Stop | ServiceControl::Shutdown => {
                s2.notify_one();
                ServiceControlHandlerResult::NoError
            }
            ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
            _ => ServiceControlHandlerResult::NotImplemented,
        })?;
        let set = |state, accept| {
            status.set_service_status(ServiceStatus {
                service_type: ServiceType::OWN_PROCESS,
                current_state: state,
                controls_accepted: accept,
                exit_code: ServiceExitCode::Win32(0),
                checkpoint: 0,
                wait_hint: Duration::from_secs(10),
                process_id: None,
            })
        };
        set(ServiceState::Running, ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN)?;
        let res = tokio::runtime::Runtime::new()?.block_on(crate::serve(args, async move { stop.notified().await }));
        if let Err(e) = &res {
            tracing::error!("sunucu durdu: {e:#}");
        }
        // A non-zero exit code is what makes the SCM apply the restart actions.
        status.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: ServiceState::Stopped,
            controls_accepted: ServiceControlAccept::empty(),
            exit_code: if res.is_ok() { ServiceExitCode::Win32(0) } else { ServiceExitCode::ServiceSpecific(1) },
            checkpoint: 0,
            wait_hint: Duration::default(),
            process_id: None,
        })?;
        res
    }

    fn denied(e: windows_service::Error) -> anyhow::Error {
        anyhow::anyhow!("Servis yöneticisine erişilemedi ({e}). Komutu Yönetici olarak çalıştırın.")
    }

    fn no_links(p: &Path) -> anyhow::Result<()> {
        use std::os::windows::fs::MetadataExt;
        let Ok(m) = std::fs::symlink_metadata(p) else { return Ok(()) };
        anyhow::ensure!(m.file_attributes() & 0x400 == 0, "{} bir bağlantı noktası (reparse point); kurulum durduruldu", p.display());
        if m.is_dir() {
            for e in std::fs::read_dir(p)? {
                no_links(&e?.path())?;
            }
        }
        Ok(())
    }

    pub fn install(args: &Args) -> anyhow::Result<()> {
        let mgr = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE)
            .map_err(denied)?;
        for d in [DIR, DATA] {
            // An elevated installer must not follow a junction or symlink planted by a user,
            // neither the folder itself nor anything inside it.
            no_links(Path::new(d))?;
            // Users may create folders in ProgramData: a pre-made data folder could hold a
            // planted database with a known password. Accept it only from an earlier install.
            if Path::new(d).exists() {
                let owner = Command::new("powershell")
                    .args(["-NoProfile", "-Command", &format!(
                        "(Get-Acl -LiteralPath '{d}').GetOwner([Security.Principal.SecurityIdentifier]).Value")])
                    .output()?;
                let owner = String::from_utf8_lossy(&owner.stdout).trim().to_string();
                anyhow::ensure!(
                    owner == "S-1-5-32-544" || owner == "S-1-5-18",
                    "{d} zaten var ve sahibi Yöneticiler değil ({owner}); güvenlik için kurulum durduruldu. Klasörü inceleyip silin, sonra yeniden deneyin."
                );
            }
            std::fs::create_dir_all(d)?;
        }
        let bin = Path::new(DIR).join("roomcrow.exe");
        let exe = std::env::current_exe()?;
        if exe != bin {
            std::fs::copy(&exe, &bin)?;
        }
        // Data holds the DB, TLS key and setup code: SYSTEM, Administrators and the service only.
        // Owner reset and /reset drop whatever a user may have added to a pre-existing folder;
        // then inheritance is cut and exactly three grants remain. SIDs work on localized Windows.
        run("icacls", &[DATA, "/setowner", "*S-1-5-32-544", "/T", "/C", "/Q"])?;
        run("icacls", &[DATA, "/reset", "/T", "/C", "/Q"])?;
        run(
            "icacls",
            &[DATA, "/inheritance:r", "/grant:r", "*S-1-5-18:(OI)(CI)F", "*S-1-5-32-544:(OI)(CI)F", "*S-1-5-19:(OI)(CI)M", "/Q"],
        )?;
        // A supplied certificate is copied in, so the service account can read it under these ACLs.
        let tls = match (&args.tls_cert, &args.tls_key) {
            (Some(c), Some(k)) => {
                let (dc, dk) = (Path::new(DATA).join("custom-cert.pem"), Path::new(DATA).join("custom-key.pem"));
                std::fs::copy(c, &dc)?;
                std::fs::copy(k, &dk)?;
                Some((dc.into_os_string(), dk.into_os_string()))
            }
            _ => None,
        };

        let mut launch = vec![OsString::from("--service")];
        launch.extend(service_args(args, Path::new(DATA), tls));
        let info = ServiceInfo {
            name: NAME.into(),
            display_name: "Roomcrow".into(),
            service_type: ServiceType::OWN_PROCESS,
            start_type: ServiceStartType::AutoStart,
            error_control: ServiceErrorControl::Normal,
            executable_path: bin.clone(),
            launch_arguments: launch,
            dependencies: vec![],
            // Least privilege: LocalService has no admin rights and only network-anonymous access.
            account_name: Some(r"NT AUTHORITY\LocalService".into()),
            account_password: None,
        };
        let svc = mgr.create_service(&info, ServiceAccess::CHANGE_CONFIG | ServiceAccess::START)?;
        svc.set_description("Roomcrow toplantı odası ekran sunucusu")?;
        // Restart also when the server exits with an error, not only on a crash.
        svc.set_failure_actions_on_non_crash_failures(true)?;
        svc.update_failure_actions(ServiceFailureActions {
            reset_period: ServiceFailureResetPeriod::After(Duration::from_secs(86400)),
            reboot_msg: None,
            command: None,
            actions: Some(vec![
                ServiceAction { action_type: ServiceActionType::Restart, delay: Duration::from_secs(5) },
                ServiceAction { action_type: ServiceActionType::Restart, delay: Duration::from_secs(30) },
            ]),
        })?;

        // Inbound on the panel port and mDNS, from the same networks the server itself accepts:
        // every private range by default, so screens and admins on other VLANs get through.
        let program = format!("program={}", bin.display());
        let port = format!("localport={}", args.port);
        let nets = if args.allow.is_empty() { crate::security::default_allow() } else { args.allow.clone() };
        let remote = format!("remoteip={}", nets.iter().map(ToString::to_string).collect::<Vec<_>>().join(","));
        let _ = Command::new("netsh").args(["advfirewall", "firewall", "delete", "rule", "name=Roomcrow"]).status();
        run("netsh", &["advfirewall", "firewall", "add", "rule", "name=Roomcrow", "dir=in", "action=allow", "protocol=TCP", &port, &remote, &program])?;
        run("netsh", &["advfirewall", "firewall", "add", "rule", "name=Roomcrow", "dir=in", "action=allow", "protocol=UDP", "localport=5353", &remote, &program])?;

        svc.start(&[] as &[&str])?;
        println!(
            "Roomcrow servisi kuruldu ve başlatıldı.
  Panel:         https://<bu-sunucu>:{}
  Kurulum kodu:  {DATA}\\setup-code.txt (yalnız Yöneticiler okuyabilir)
  Günlük:        {DATA}\\roomcrow.log",
            args.port
        );
        if args.open {
            std::thread::sleep(Duration::from_secs(3));
            open_browser(args.port, &args.data_dir);
        }
        Ok(())
    }

    fn open_browser(port: u16, data: &Path) {
        use std::os::windows::process::CommandExt;
        // The setup code travels in the URL fragment: it stays in the browser and is never sent to
        // any server. Only the installing administrator can read the code file.
        let mut code = None;
        for _ in 0..10 {
            code = std::fs::read_to_string(data.join("setup-code.txt")).ok().map(|c| c.trim().to_string()).filter(|c| !c.is_empty());
            if code.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        let url = match code {
            Some(c) => format!("https://localhost:{port}/#setup={c}"),
            None => format!("https://localhost:{port}"),
        };
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &format!("Start-Process '{url}'")])
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .status();
    }

    /// Double-click install: ask for admin rights if needed, install, open the panel.
    /// The browser opens with the setup code already filled in, so the first run is: double-click, set a password.
    pub fn guided() -> anyhow::Result<()> {
        let exe = std::env::current_exe()?;
        let admin = Command::new("net").arg("session").output().is_ok_and(|o| o.status.success());
        println!("Roomcrow kuruluyor… / Installing Roomcrow…");
        if admin {
            let args = <crate::Args as clap::Parser>::parse_from([exe.as_os_str(), "--install".as_ref(), "--open".as_ref()]);
            return install(&args);
        }
        let ps = format!("Start-Process -FilePath '{}' -ArgumentList '--install','--open' -Verb RunAs -Wait", exe.display());
        let st = Command::new("powershell").args(["-NoProfile", "-Command", &ps]).status()?;
        anyhow::ensure!(st.success(), "Kurulum için yönetici izni gerekli. / Administrator permission is required.");
        Ok(())
    }

    pub fn is_installed() -> bool {
        ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
            .and_then(|m| m.open_service(NAME, ServiceAccess::QUERY_STATUS))
            .is_ok()
    }

    pub fn uninstall() -> anyhow::Result<()> {
        let mgr = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT).map_err(denied)?;
        let svc = mgr.open_service(NAME, ServiceAccess::QUERY_STATUS | ServiceAccess::STOP | ServiceAccess::DELETE)?;
        if svc.query_status()?.current_state != ServiceState::Stopped {
            let _ = svc.stop();
            for _ in 0..20 {
                std::thread::sleep(Duration::from_millis(500));
                if svc.query_status()?.current_state == ServiceState::Stopped {
                    break;
                }
            }
        }
        svc.delete()?;
        let _ = Command::new("netsh").args(["advfirewall", "firewall", "delete", "rule", "name=Roomcrow"]).status();
        println!("Roomcrow servisi kaldırıldı. Veriler korunuyor: {DATA}");
        Ok(())
    }
}

#[cfg(windows)]
pub use win::{dispatch as run_windows, guided, install, is_installed, uninstall};
