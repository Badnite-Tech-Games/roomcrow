//! `roomcrow --screen <server>`: turns a Linux or Windows PC into a managed door screen.
//! It registers a screen identity, opens the door page in a kiosk browser (Chromium, Chrome or Edge),
//! restarts the browser if it dies, and carries out the panel's native commands (reboot, volume,
//! brightness, screenshot, restart, exit kiosk) by long-polling the server. The server's certificate
//! is trusted only by its SPKI pin, which must be given on the first run (`--pin`, from the panel).
use anyhow::{anyhow, bail, Context};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Serialize, Deserialize, Default)]
struct Conf {
    server: String,
    pin: String,
    token: Option<String>,
}

fn dir() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into())).join("Roomcrow").join("screen")
    } else if let Some(x) = std::env::var_os("XDG_DATA_HOME") {
        PathBuf::from(x).join("roomcrow-screen")
    } else {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| ".".into())).join(".local/share/roomcrow-screen")
    }
}

/// "10.0.0.5", "srv:8787" or "https://srv:8787/..." -> "https://srv:8787".
pub fn base_url(s: &str) -> anyhow::Result<String> {
    let s = s.trim().trim_end_matches('/');
    let rest = s.strip_prefix("https://").unwrap_or(s);
    if rest.contains("://") {
        bail!("only https:// server addresses are supported");
    }
    let host_port = rest.split('/').next().unwrap_or("");
    if host_port.is_empty() || !host_port.chars().all(|c| c.is_ascii_alphanumeric() || ".-:[]".contains(c)) {
        bail!("bad server address: {s}");
    }
    // A port is present when the text after the last ':' is a number and the host is not a bare IPv6.
    let has_port = host_port.rsplit_once(':').is_some_and(|(h, p)| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) && (!h.contains(':') || h.ends_with(']')));
    Ok(if has_port { format!("https://{host_port}") } else { format!("https://{host_port}:8787") })
}

// ---------- certificate pinning ----------

/// One DER element: (content, whole element, rest).
fn der(b: &[u8]) -> Option<(&[u8], &[u8], &[u8])> {
    let l0 = *b.get(1)? as usize;
    let (len, hdr) = if l0 < 0x80 {
        (l0, 2)
    } else {
        let n = l0 & 0x7f;
        if !(1..=4).contains(&n) {
            return None;
        }
        (b.get(2..2 + n)?.iter().fold(0usize, |a, &x| (a << 8) | x as usize), 2 + n)
    };
    let end = hdr.checked_add(len)?;
    Some((b.get(hdr..end)?, &b[..end], &b[end..]))
}

/// SubjectPublicKeyInfo of an X.509 certificate (the 7th field of tbsCertificate, after the optional version).
fn spki(cert: &[u8]) -> Option<&[u8]> {
    let (c, _, _) = der(cert)?;
    let (mut tbs, _, _) = der(c)?;
    if tbs.first() == Some(&0xA0) {
        tbs = der(tbs)?.2;
    }
    for _ in 0..5 {
        tbs = der(tbs)?.2; // serial, signature, issuer, validity, subject
    }
    Some(der(tbs)?.1)
}

#[derive(Debug)]
struct Pin {
    want: String,
    algs: rustls::crypto::WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for Pin {
    fn verify_server_cert(&self, ee: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, rustls::Error> {
        match spki(ee.as_ref()).map(crate::tls::spki_pin) {
            Some(got) if got == self.want => Ok(ServerCertVerified::assertion()),
            _ => Err(rustls::Error::General("server certificate does not match the pin".into())),
        }
    }
    fn verify_tls12_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(m, c, d, &self.algs)
    }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(m, c, d, &self.algs)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algs.supported_schemes()
    }
}

fn client(pin: &str) -> anyhow::Result<reqwest::Client> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let algs = provider.signature_verification_algorithms;
    let cfg = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Pin { want: pin.to_string(), algs }))
        .with_no_client_auth();
    Ok(reqwest::Client::builder().use_preconfigured_tls(cfg).timeout(Duration::from_secs(40)).build()?)
}

// ---------- browser ----------

fn which(name: &str) -> Option<PathBuf> {
    let exe = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(&exe)).find(|p| p.is_file())
}

fn browser() -> Option<PathBuf> {
    if cfg!(windows) {
        let pf = |v: &str, rest: &str| std::env::var_os(v).map(|p| PathBuf::from(p).join(rest));
        [
            pf("ProgramFiles(x86)", r"Microsoft\Edge\Application\msedge.exe"),
            pf("ProgramFiles", r"Microsoft\Edge\Application\msedge.exe"),
            pf("ProgramFiles", r"Google\Chrome\Application\chrome.exe"),
            pf("LOCALAPPDATA", r"Google\Chrome\Application\chrome.exe"),
        ]
        .into_iter()
        .flatten()
        .find(|p| p.is_file())
    } else {
        ["chromium", "chromium-browser", "google-chrome", "google-chrome-stable", "microsoft-edge"].iter().find_map(|n| which(n))
    }
}

struct Kiosk {
    child: Option<Child>,
    /// False after "exit kiosk": the browser stays closed until "restart app" or the agent restarts.
    on: bool,
    pin: String,
}

impl Kiosk {
    fn running(&mut self) -> bool {
        self.child.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None)))
    }

    fn launch(&mut self, url: &str) -> anyhow::Result<()> {
        let b = browser().ok_or_else(|| anyhow!("no Chromium, Chrome or Edge found"))?;
        let profile = dir().join("browser");
        let args = [
            format!("--kiosk={url}"),
            format!("--user-data-dir={}", profile.display()),
            // Honoured only with a dedicated --user-data-dir: this server's key is accepted on top of the system's CAs.
            format!("--ignore-certificate-errors-spki-list={}", self.pin),
            "--edge-kiosk-type=fullscreen".into(),
            "--noerrdialogs".into(),
            "--disable-session-crashed-bubble".into(),
            "--disable-infobars".into(),
            "--no-first-run".into(),
            "--no-default-browser-check".into(),
            "--autoplay-policy=no-user-gesture-required".into(),
            "--disable-features=Translate".into(),
            "--check-for-update-interval=31536000".into(),
        ];
        // A Linux box booted to a console (no desktop) gets the Cage kiosk compositor around the browser.
        let headless = !cfg!(windows) && std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_none();
        let mut cmd = match which("cage").filter(|_| headless) {
            Some(cage) => {
                let mut c = Command::new(cage);
                c.arg("--").arg(&b);
                c
            }
            None => Command::new(&b),
        };
        cmd.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        self.child = Some(cmd.spawn().with_context(|| format!("starting {}", b.display()))?);
        Ok(())
    }

    fn kill(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        // Edge and Chrome hand off to a running instance: end every process on our own profile.
        if cfg!(windows) {
            let prof = dir().join("browser").display().to_string().replace('\'', "''");
            ps(&format!("Get-CimInstance Win32_Process -Filter \"Name='msedge.exe' or Name='chrome.exe'\" | Where-Object {{ $_.CommandLine -like '*{prof}*' }} | ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }}"));
        }
    }

}

// ---------- native commands ----------

/// Runs a helper program with a 20 s limit (a hung tool must not block later commands); stdout on success.
fn run_out(cmd: &str, args: &[&str]) -> Option<Vec<u8>> {
    let mut c = Command::new(cmd).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut out = c.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut b = vec![];
        let _ = std::io::Read::read_to_end(&mut std::io::Read::take(&mut out, 16 << 20), &mut b);
        b
    });
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    loop {
        match c.try_wait() {
            Ok(Some(st)) => return reader.join().ok().filter(|_| st.success()),
            Ok(None) if std::time::Instant::now() < deadline => std::thread::sleep(Duration::from_millis(100)),
            _ => {
                let _ = c.kill();
                let _ = c.wait();
                return None;
            }
        }
    }
}

fn run(cmd: &str, args: &[&str]) -> bool {
    run_out(cmd, args).is_some()
}

fn ps(script: &str) -> bool {
    run("powershell", &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
}

/// Windows Core Audio through COM (the default output device). Only numbers are formatted into it.
const WIN_AUDIO: &str = r#"Add-Type -TypeDefinition @'
using System.Runtime.InteropServices;
[Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioEndpointVolume { int f(); int g(); int h(); int i(); int SetMasterVolumeLevelScalar(float l, System.Guid c); int j(); int GetMasterVolumeLevelScalar(out float l); int k(); int l(); int m(); int n(); int SetMute([MarshalAs(UnmanagedType.Bool)] bool m, System.Guid c); int GetMute(out bool m); }
[Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDevice { int Activate(ref System.Guid id, int ctx, int p, out IAudioEndpointVolume v); }
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDeviceEnumerator { int f(); int GetDefaultAudioEndpoint(int flow, int role, out IMMDevice d); }
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MMDeviceEnumerator { }
public class RcAudio {
  static IAudioEndpointVolume V() { IMMDevice d; Marshal.ThrowExceptionForHR(((IMMDeviceEnumerator)new MMDeviceEnumerator()).GetDefaultAudioEndpoint(0, 1, out d)); IAudioEndpointVolume v; var id = typeof(IAudioEndpointVolume).GUID; Marshal.ThrowExceptionForHR(d.Activate(ref id, 23, 0, out v)); return v; }
  public static void Set(float l) { Marshal.ThrowExceptionForHR(V().SetMasterVolumeLevelScalar(l, System.Guid.Empty)); }
  public static void Mute(bool m) { Marshal.ThrowExceptionForHR(V().SetMute(m, System.Guid.Empty)); }
}
'@
"#;

fn volume(pct: u8) -> bool {
    if cfg!(windows) {
        return ps(&format!("{WIN_AUDIO}[RcAudio]::Set({})", pct as f32 / 100.0));
    }
    let p = format!("{pct}%");
    run("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{:.2}", pct as f32 / 100.0)])
        || run("pactl", &["set-sink-volume", "@DEFAULT_SINK@", &p])
        || run("amixer", &["-q", "sset", "Master", &p])
}

fn mute(on: bool) -> bool {
    if cfg!(windows) {
        return ps(&format!("{WIN_AUDIO}[RcAudio]::Mute(${on})"));
    }
    let v = if on { "1" } else { "0" };
    run("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", v]) || run("pactl", &["set-sink-mute", "@DEFAULT_SINK@", v]) || run("amixer", &["-q", "sset", "Master", if on { "mute" } else { "unmute" }])
}

fn brightness(pct: u8) -> bool {
    if cfg!(windows) {
        // Laptops and all-in-ones only; external monitors ignore it.
        return ps(&format!("Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods | Invoke-CimMethod -MethodName WmiSetBrightness -Arguments @{{Timeout=0;Brightness={pct}}}"));
    }
    run("brightnessctl", &["set", &format!("{pct}%")]) || run("ddcutil", &["setvcp", "10", &pct.to_string()])
}

fn reboot() -> bool {
    if cfg!(windows) {
        return run("shutdown", &["/r", "/t", "5", "/f"]);
    }
    run("systemctl", &["reboot"]) || run("sudo", &["-n", "/sbin/reboot"])
}

/// JPEG of the whole screen, or None when no capture tool works.
fn screenshot() -> Option<Vec<u8>> {
    if cfg!(windows) {
        let f = dir().join("shot.jpg");
        let _ = std::fs::remove_file(&f);
        let p = f.display().to_string().replace('\'', "''");
        ps(&format!(
            "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; Add-Type -Name D -Namespace W -MemberDefinition '[DllImport(\"user32.dll\")] public static extern bool SetProcessDPIAware();'; [void][W.D]::SetProcessDPIAware(); \
             $b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $i=New-Object System.Drawing.Bitmap $b.Width,$b.Height; $g=[System.Drawing.Graphics]::FromImage($i); \
             $g.CopyFromScreen($b.Left,$b.Top,0,0,$i.Size); $i.Save('{p}',[System.Drawing.Imaging.ImageFormat]::Jpeg)"
        ));
        let r = std::fs::read(&f).ok();
        let _ = std::fs::remove_file(&f);
        return r;
    }
    let out = |cmd: &str, args: &[&str]| run_out(cmd, args).filter(|b| b.starts_with(&[0xFF, 0xD8]));
    out("grim", &["-t", "jpeg", "-q", "70", "-"]).or_else(|| out("import", &["-window", "root", "-quality", "70", "jpeg:-"]))
}

// ---------- main loop ----------

fn save(conf: &Conf) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir())?;
    crate::tls::write_private(&dir().join("screen.json"), serde_json::to_string_pretty(conf)?.as_bytes())?;
    Ok(())
}

async fn register(http: &reqwest::Client, base: &str) -> anyhow::Result<String> {
    let platform = if cfg!(windows) { "windows" } else { "linux" };
    let r: Value = http.post(format!("{base}/api/device/register")).json(&json!({ "platform": platform })).send().await?.error_for_status()?.json().await?;
    r["token"].as_str().map(String::from).ok_or_else(|| anyhow!("no token in the server's answer"))
}

/// The door page URL for a fresh browser. It carries a one-time code (60 s), never the token itself:
/// a browser's command line is visible to other local users. The page swaps the code for the token.
async fn display_url(http: &reqwest::Client, base: &str, token: &str) -> String {
    let code = async {
        let r: Value = http.post(format!("{base}/api/agent/handoff")).bearer_auth(token).send().await.ok()?.error_for_status().ok()?.json().await.ok()?;
        r["code"].as_str().map(String::from)
    };
    match code.await {
        Some(c) => format!("{base}/display#agent=1&handoff={c}"),
        // Server away: the profile still holds the token from an earlier start.
        None => format!("{base}/display#agent=1"),
    }
}

pub fn main(server: &str, pin: Option<&str>, autostart: bool) -> anyhow::Result<()> {
    let base = base_url(server)?;
    let path = dir().join("screen.json");
    let mut conf: Conf = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if let Some(p) = pin {
        let p = p.trim();
        if p.len() != 44 || !p.ends_with('=') {
            bail!("--pin must be the 44-character fingerprint from Settings > Network in the panel");
        }
        if conf.pin != p || conf.server != base {
            conf = Conf { server: base.clone(), pin: p.to_string(), token: None };
        }
    } else if conf.pin.is_empty() || conf.server != base {
        bail!("first run needs --pin <fingerprint> (panel: Settings > Network > Certificate fingerprint)");
    }
    save(&conf)?;
    if autostart {
        install_autostart(&base)?;
    }
    tokio::runtime::Runtime::new()?.block_on(run_loop(conf))
}

async fn run_loop(mut conf: Conf) -> anyhow::Result<()> {
    let http = client(&conf.pin)?;
    let base = conf.server.clone();
    let token = loop {
        match &conf.token {
            Some(t) => break t.clone(),
            None => match register(&http, &base).await {
                Ok(t) => {
                    conf.token = Some(t);
                    save(&conf)?;
                }
                Err(e) => {
                    eprintln!("cannot reach {base}: {e:#}; retrying in 10 s");
                    tokio::time::sleep(Duration::from_secs(10)).await;
                }
            },
        }
    };
    let kiosk = Arc::new(Mutex::new(Kiosk { child: None, on: true, pin: conf.pin.clone() }));
    let current = Arc::new(Mutex::new(token.clone()));
    {
        // Restarts the browser when it has exited (crash, Alt+F4) while the kiosk is on.
        let (k, cur, http, base) = (kiosk.clone(), current.clone(), http.clone(), base.clone());
        tokio::spawn(async move {
            loop {
                let need = {
                    let mut k = k.lock().unwrap();
                    k.on && !k.running()
                };
                if need {
                    let tok = cur.lock().unwrap().clone();
                    let url = display_url(&http, &base, &tok).await;
                    let mut k = k.lock().unwrap();
                    if k.on && !k.running() {
                        if let Err(e) = k.launch(&url) {
                            eprintln!("browser: {e:#}");
                        }
                    }
                }
                tokio::time::sleep(Duration::from_secs(3)).await;
            }
        });
    }
    println!("Roomcrow screen agent: {base} (the screen shows a pairing code; add it in the panel)");
    let mut token = token;
    loop {
        let r = http.get(format!("{base}/api/agent/poll")).bearer_auth(&token).send().await;
        let cmds: Vec<Value> = match r {
            Ok(r) if r.status() == reqwest::StatusCode::UNAUTHORIZED => {
                // Unpaired in the panel: take a new identity and reopen the page with it.
                match register(&http, &base).await {
                    Ok(t) => {
                        token = t;
                        conf.token = Some(token.clone());
                        save(&conf)?;
                        *current.lock().unwrap() = token.clone();
                        kiosk.lock().unwrap().kill();
                    }
                    Err(_) => tokio::time::sleep(Duration::from_secs(10)).await,
                }
                continue;
            }
            Ok(r) if r.status().is_success() => r.json().await.unwrap_or_default(),
            _ => {
                tokio::time::sleep(Duration::from_secs(5)).await;
                continue;
            }
        };
        for c in cmds {
            let arg = c["arg"].as_u64().map(|n| n.min(100) as u8);
            match c["cmd"].as_str().unwrap_or("") {
                "reboot" => {
                    reboot();
                }
                "volume" => {
                    volume(arg.unwrap_or(50));
                }
                "mute" => {
                    mute(c["arg"].as_bool().unwrap_or(true));
                }
                "brightness" => {
                    brightness(arg.unwrap_or(70).max(1));
                }
                "restart_app" => {
                    let mut k = kiosk.lock().unwrap();
                    k.on = true;
                    k.kill();
                }
                "exit_kiosk" => {
                    let mut k = kiosk.lock().unwrap();
                    k.on = false;
                    k.kill();
                }
                "screenshot" => {
                    // Only the kiosk: with the browser closed the screen shows someone's desktop.
                    if !kiosk.lock().unwrap().running() {
                        continue;
                    }
                    if let Some(img) = tokio::task::spawn_blocking(screenshot).await.ok().flatten() {
                        let _ = http.post(format!("{base}/api/display/screenshot")).bearer_auth(&token).header("content-type", "image/jpeg").body(img).send().await;
                    }
                }
                _ => {}
            }
        }
    }
}

/// Starts the agent at login: a Scheduled Task on Windows, an XDG autostart entry on Linux desktops.
fn install_autostart(base: &str) -> anyhow::Result<()> {
    let exe = std::env::current_exe()?;
    if cfg!(windows) {
        let tr = format!("\"{}\" --screen {base}", exe.display());
        if !run("schtasks", &["/Create", "/F", "/SC", "ONLOGON", "/RL", "LIMITED", "/TN", "Roomcrow Screen", "/TR", &tr]) {
            bail!("could not create the 'Roomcrow Screen' scheduled task");
        }
    } else {
        let home = std::env::var_os("HOME").filter(|h| !h.is_empty()).ok_or_else(|| anyhow!("HOME is not set"))?;
        let d = PathBuf::from(home).join(".config/autostart");
        std::fs::create_dir_all(&d)?;
        std::fs::write(d.join("roomcrow-screen.desktop"), desktop_entry(&exe, base))?;
    }
    println!("Autostart installed.");
    Ok(())
}

fn desktop_entry(exe: &Path, base: &str) -> String {
    format!("[Desktop Entry]\nType=Application\nName=Roomcrow Screen\nExec=\"{}\" --screen {base}\nX-GNOME-Autostart-enabled=true\n", exe.display())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        assert_eq!(base_url("10.0.0.5").unwrap(), "https://10.0.0.5:8787");
        assert_eq!(base_url("srv:9000").unwrap(), "https://srv:9000");
        assert_eq!(base_url("https://srv.local:8787/display").unwrap(), "https://srv.local:8787");
        assert_eq!(base_url("[fe80::1]:8787").unwrap(), "https://[fe80::1]:8787");
        assert!(base_url("http://srv").is_err());
        assert!(base_url("srv;rm -rf").is_err());
    }

    #[test]
    fn spki_matches_rcgen() {
        let key = rcgen::KeyPair::generate().unwrap();
        let cert = rcgen::CertificateParams::new(vec!["x".into()]).unwrap().self_signed(&key).unwrap();
        assert_eq!(spki(cert.der()).unwrap(), key.public_key_der().as_slice());
    }
}
