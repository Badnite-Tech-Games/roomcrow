//! E-mail: SMTP out (confirmations, iMIP replies) and one IMAP mailbox in (calendar invitations and
//! "book ..." messages). The IMAP client is a small hand-written one over tokio-rustls.
use super::{
    book_in, cfg_get, cfg_set, clean_email, clean_title,
    hooks::{emit, emit_booking},
    ics, iso, valid_span, NewEvent,
};
use crate::{
    api::{bad, Admin, ApiError, R},
    audit::record,
    db::now,
    Shared,
};
use axum::{extract::State, Json};
use chrono::{NaiveDate, NaiveTime};
use lettre::{
    message::{header::ContentType, Mailbox, MultiPart, SinglePart},
    transport::smtp::{
        authentication::Credentials,
        client::{Tls, TlsParameters},
    },
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
};
use rustls::{
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::CryptoProvider,
    pki_types::{CertificateDer, ServerName, UnixTime},
    DigitallySignedStruct, SignatureScheme,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    net::TcpStream,
    time::timeout,
};

// ---------- configuration ----------

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct SmtpCfg {
    host: String,
    port: u16,
    /// tls (implicit), starttls or none
    security: String,
    user: String,
    password: String,
    from: String,
    accept_invalid: bool,
}
impl Default for SmtpCfg {
    fn default() -> Self {
        Self { host: String::new(), port: 587, security: "starttls".into(), user: String::new(), password: String::new(), from: String::new(), accept_invalid: false }
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct ImapCfg {
    enabled: bool,
    host: String,
    port: u16,
    /// tls (implicit) or starttls
    security: String,
    user: String,
    password: String,
    folder: String,
    accept_invalid: bool,
    /// seen | delete | move
    after: String,
    move_to: String,
    allowed_domains: Vec<String>,
    /// Name of our own mail server in Authentication-Results; only its header is trusted.
    authserv_id: String,
}
impl Default for ImapCfg {
    fn default() -> Self {
        Self {
            enabled: false,
            host: String::new(),
            port: 993,
            security: "tls".into(),
            user: String::new(),
            password: String::new(),
            folder: "INBOX".into(),
            accept_invalid: false,
            after: "seen".into(),
            move_to: String::new(),
            allowed_domains: vec![],
            authserv_id: String::new(),
        }
    }
}

#[derive(Default, Clone, Serialize)]
struct Status {
    last_check: Option<i64>,
    error: Option<String>,
    processed: i64,
}
static STATUS: Mutex<Option<Status>> = Mutex::new(None);
static CYCLE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub async fn smtp_public(st: &Shared) -> Value {
    let c: SmtpCfg = cfg_get(st, "smtp").await;
    json!({ "configured": !c.host.is_empty(), "host": c.host, "port": c.port, "security": c.security, "user": c.user,
            "from": c.from, "accept_invalid": c.accept_invalid, "has_password": !c.password.is_empty() })
}

pub async fn imap_public(st: &Shared) -> Value {
    let c: ImapCfg = cfg_get(st, "imap").await;
    let s = STATUS.lock().unwrap().clone().unwrap_or_default();
    json!({ "enabled": c.enabled, "configured": !c.host.is_empty(), "host": c.host, "port": c.port, "security": c.security, "user": c.user,
            "folder": c.folder, "accept_invalid": c.accept_invalid, "after": c.after, "move_to": c.move_to,
            "allowed_domains": c.allowed_domains, "authserv_id": c.authserv_id, "has_password": !c.password.is_empty(), "status": s })
}

fn clean_host(h: &str) -> R<String> {
    let h = h.trim();
    if h.is_empty() || h.len() > 200 || h.chars().any(|c| c.is_whitespace() || c.is_control() || "/\\@".contains(c)) {
        return Err(bad("sunucu adı geçersiz"));
    }
    Ok(h.to_string())
}

fn clean_sec(s: &str, allow_none: bool) -> R<String> {
    match s {
        "tls" | "starttls" => Ok(s.into()),
        "none" if allow_none => Ok(s.into()),
        _ => Err(bad("güvenlik türü geçersiz")),
    }
}

fn no_ctl(s: &str) -> R<String> {
    let s = s.trim();
    if s.len() > 200 || s.chars().any(char::is_control) {
        return Err(bad("geçersiz karakter"));
    }
    Ok(s.to_string())
}

#[derive(Deserialize)]
pub struct SmtpPut {
    host: String,
    port: u16,
    security: String,
    user: String,
    /// Absent = keep the stored one, empty = remove.
    password: Option<String>,
    from: String,
    #[serde(default)]
    accept_invalid: bool,
}

pub async fn smtp_put(a: Admin, State(st): State<Shared>, Json(r): Json<SmtpPut>) -> R<Json<Value>> {
    let old: SmtpCfg = cfg_get(&st, "smtp").await;
    let c = if r.host.trim().is_empty() {
        SmtpCfg::default() // empty host switches e-mail sending off
    } else {
        SmtpCfg {
            host: clean_host(&r.host)?,
            port: r.port.max(1),
            security: clean_sec(&r.security, true)?,
            user: no_ctl(&r.user)?,
            password: match &r.password {
                Some(p) => no_ctl(p)?,
                None => old.password,
            },
            from: clean_email(&r.from)?,
            accept_invalid: r.accept_invalid,
        }
    };
    cfg_set(&st, "smtp", &c).await?;
    a.log(&st, "integration.smtp_set", None, json!({ "host": c.host, "accept_invalid": c.accept_invalid })).await;
    st.hub.changed();
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct ImapPut {
    enabled: bool,
    host: String,
    port: u16,
    security: String,
    user: String,
    password: Option<String>,
    folder: String,
    #[serde(default)]
    accept_invalid: bool,
    after: String,
    #[serde(default)]
    move_to: String,
    #[serde(default)]
    allowed_domains: Vec<String>,
    #[serde(default)]
    authserv_id: String,
}

pub async fn imap_put(a: Admin, State(st): State<Shared>, Json(r): Json<ImapPut>) -> R<Json<Value>> {
    let old: ImapCfg = cfg_get(&st, "imap").await;
    let c = if r.host.trim().is_empty() {
        ImapCfg::default()
    } else {
        if !["seen", "delete", "move"].contains(&r.after.as_str()) {
            return Err(bad("geçersiz seçim"));
        }
        let domains = r.allowed_domains.iter().map(|d| d.trim().trim_start_matches('@').to_ascii_lowercase()).filter(|d| !d.is_empty()).take(50).collect::<Vec<_>>();
        if domains.iter().any(|d| d.len() > 100 || d.contains(char::is_whitespace) || !d.contains('.')) {
            return Err(bad("alan adı geçersiz"));
        }
        ImapCfg {
            enabled: r.enabled,
            host: clean_host(&r.host)?,
            port: r.port.max(1),
            security: clean_sec(&r.security, false)?,
            user: no_ctl(&r.user)?,
            password: match &r.password {
                Some(p) => no_ctl(p)?,
                None => old.password,
            },
            folder: Some(no_ctl(&r.folder)?).filter(|f| !f.is_empty()).unwrap_or_else(|| "INBOX".into()),
            accept_invalid: r.accept_invalid,
            after: r.after,
            move_to: no_ctl(&r.move_to)?,
            allowed_domains: domains,
            authserv_id: no_ctl(&r.authserv_id)?.to_ascii_lowercase(),
        }
    };
    cfg_set(&st, "imap", &c).await?;
    a.log(&st, "integration.imap_set", None, json!({ "host": c.host, "enabled": c.enabled, "accept_invalid": c.accept_invalid })).await;
    st.hub.changed();
    Ok(Json(json!({ "ok": true })))
}

// ---------- SMTP ----------

fn short(e: impl std::fmt::Display) -> String {
    e.to_string().chars().take(200).collect()
}

pub async fn send(st: &Shared, to: &str, subject: &str, text: &str, cal: Option<(&str, String)>) -> Result<(), String> {
    let c: SmtpCfg = cfg_get(st, "smtp").await;
    if c.host.is_empty() || c.from.is_empty() {
        return Err("e-posta gönderimi ayarlanmamış".into());
    }
    let from: Mailbox = format!("Roomcrow <{}>", c.from).parse().map_err(short)?;
    let to: Mailbox = to.parse().map_err(short)?;
    let b = Message::builder().from(from).to(to).subject(subject);
    let msg = match cal {
        None => b.header(ContentType::TEXT_PLAIN).body(text.to_string()),
        Some((method, ics)) => {
            let ct = ContentType::parse(&format!("text/calendar; method={method}; charset=UTF-8")).map_err(short)?;
            b.multipart(MultiPart::alternative().singlepart(SinglePart::plain(text.to_string())).singlepart(SinglePart::builder().header(ct).body(ics)))
        }
    }
    .map_err(short)?;
    let mut p = TlsParameters::builder(c.host.clone());
    if c.accept_invalid {
        p = p.dangerous_accept_invalid_certs(true).dangerous_accept_invalid_hostnames(true);
    }
    let p = p.build_rustls().map_err(short)?;
    let mut t = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&c.host).port(c.port).timeout(Some(Duration::from_secs(20)));
    t = match c.security.as_str() {
        "tls" => t.tls(Tls::Wrapper(p)),
        "starttls" => t.tls(Tls::Required(p)),
        _ => t,
    };
    if !c.user.is_empty() {
        t = t.credentials(Credentials::new(c.user.clone(), c.password.clone()));
    }
    t.build().send(msg).await.map(|_| ()).map_err(short)
}

#[derive(Deserialize)]
pub struct TestReq {
    to: String,
}

pub async fn smtp_test(a: Admin, State(st): State<Shared>, Json(r): Json<TestReq>) -> R<Json<Value>> {
    let to = clean_email(&r.to)?;
    let res = send(&st, &to, "Roomcrow test", "This is a test e-mail from Roomcrow. E-mail sending works.", None).await;
    if let Err(e) = &res {
        tracing::warn!("test e-postası gönderilemedi: {e}");
    }
    a.log(&st, "integration.smtp_test", None, json!({ "ok": res.is_ok() })).await;
    // The server's own error text stays in the log; the panel gets a generic message.
    let unset = res.as_ref().err().is_some_and(|e| e.starts_with("e-posta gönderimi ayarlanmamış"));
    let error = res.err().map(|_| if unset { "e-posta gönderimi ayarlanmamış" } else { "gönderilemedi, sunucu ayarlarını kontrol edin" });
    Ok(Json(json!({ "ok": error.is_none(), "error": error })))
}

pub async fn confirm(st: &Shared, to: &str, room: &str, title: &str, start: i64, end: i64) {
    let text = format!("Your booking is confirmed.\n\nRoom: {room}\nTitle: {title}\nFrom: {}\nTo: {}\n", iso(start), iso(end));
    if let Err(e) = send(st, to, &format!("Booking confirmed: {title}"), &text, None).await {
        tracing::warn!("onay e-postası gönderilemedi: {e}");
    }
}

fn ics_stamp(t: i64) -> String {
    chrono::DateTime::from_timestamp(t, 0).map(|d| d.format("%Y%m%dT%H%M%SZ").to_string()).unwrap_or_default()
}

/// iMIP REPLY: ACCEPTED or DECLINED on behalf of the room.
fn reply_ics(e: &ics::VEv, partstat: &str, room_addr: &str, room_name: &str, start: i64, end: i64) -> String {
    let esc = |s: &str| s.replace(['\r', '\n', ';', ',', '"'], " ");
    format!(
        "BEGIN:VCALENDAR\r\nPRODID:-//Roomcrow//EN\r\nVERSION:2.0\r\nMETHOD:REPLY\r\nBEGIN:VEVENT\r\nUID:{}\r\nDTSTAMP:{}\r\nDTSTART:{}\r\nDTEND:{}\r\nSEQUENCE:{}\r\nSUMMARY:{}\r\nORGANIZER:mailto:{}\r\nATTENDEE;PARTSTAT={};CN=\"{}\":mailto:{}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        e.uid.replace(['\r', '\n'], ""),
        ics_stamp(now()),
        ics_stamp(start),
        ics_stamp(end),
        e.seq,
        esc(&e.summary),
        e.organizer_email.as_deref().unwrap_or(""),
        partstat,
        esc(room_name),
        room_addr
    )
}

// ---------- IMAP client ----------

trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}

#[derive(Debug)]
struct NoVerify(Arc<CryptoProvider>);
impl ServerCertVerifier for NoVerify {
    fn verify_server_cert(&self, _: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(m, c, d, &self.0.signature_verification_algorithms)
    }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(m, c, d, &self.0.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

fn tls_config(accept_invalid: bool) -> Result<Arc<rustls::ClientConfig>, String> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let b = rustls::ClientConfig::builder_with_provider(provider.clone()).with_safe_default_protocol_versions().map_err(short)?;
    let cfg = if accept_invalid {
        b.dangerous().with_custom_certificate_verifier(Arc::new(NoVerify(provider))).with_no_client_auth()
    } else {
        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        b.with_root_certificates(roots).with_no_client_auth()
    };
    Ok(Arc::new(cfg))
}

struct Imap {
    r: BufReader<Box<dyn Io>>,
    n: u32,
}

#[derive(Default)]
struct Resp {
    untagged: Vec<String>,
    lits: Vec<Vec<u8>>,
}

const STEP: Duration = Duration::from_secs(30);

fn quote(s: &str) -> Result<String, String> {
    if s.chars().any(|c| c == '\r' || c == '\n' || c == '\0') {
        return Err("geçersiz karakter".into());
    }
    Ok(format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")))
}

async fn line<R: AsyncBufReadExt + Unpin>(r: &mut R) -> Result<String, String> {
    let mut buf = vec![];
    let n = timeout(STEP, (&mut *r).take(1 << 20).read_until(b'\n', &mut buf)).await.map_err(|_| "zaman aşımı")?.map_err(short)?;
    if n == 0 {
        return Err("sunucu bağlantıyı kapattı".into());
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

impl Imap {
    async fn connect(c: &ImapCfg) -> Result<Imap, String> {
        let tcp = timeout(Duration::from_secs(15), TcpStream::connect((c.host.as_str(), c.port))).await.map_err(|_| "zaman aşımı")?.map_err(|_| "bağlanılamadı")?;
        let name = ServerName::try_from(c.host.clone()).map_err(|_| "sunucu adı geçersiz")?;
        let tls = tokio_rustls::TlsConnector::from(tls_config(c.accept_invalid)?);
        let secure_err = |e: std::io::Error| {
            if e.to_string().to_lowercase().contains("certificate") {
                "sertifika doğrulanamadı".to_string()
            } else {
                "güvenli bağlantı kurulamadı".to_string()
            }
        };
        let stream: Box<dyn Io> = if c.security == "tls" {
            Box::new(timeout(STEP, tls.connect(name, tcp)).await.map_err(|_| "zaman aşımı")?.map_err(secure_err)?)
        } else {
            let mut plain = BufReader::new(tcp);
            line(&mut plain).await?;
            plain.get_mut().write_all(b"s0 STARTTLS\r\n").await.map_err(short)?;
            loop {
                let l = line(&mut plain).await?;
                if let Some(rest) = l.strip_prefix("s0 ") {
                    if !rest.to_ascii_uppercase().starts_with("OK") {
                        return Err("sunucu STARTTLS desteklemiyor".into());
                    }
                    break;
                }
            }
            Box::new(timeout(STEP, tls.connect(name, plain.into_inner())).await.map_err(|_| "zaman aşımı")?.map_err(secure_err)?)
        };
        let mut im = Imap { r: BufReader::new(stream), n: 0 };
        if c.security == "tls" {
            line(&mut im.r).await?; // greeting
        }
        Ok(im)
    }

    async fn run(&mut self, cmd: &str) -> Result<Resp, String> {
        self.n += 1;
        let tag = format!("a{}", self.n);
        self.r.get_mut().write_all(format!("{tag} {cmd}\r\n").as_bytes()).await.map_err(short)?;
        let mut resp = Resp::default();
        loop {
            let mut full = line(&mut self.r).await?;
            if let Some(rest) = full.strip_prefix(&format!("{tag} ")) {
                return if rest.to_ascii_uppercase().starts_with("OK") { Ok(resp) } else { Err("sunucu komutu reddetti".into()) };
            }
            // A line ending in {n} announces n bytes of literal data, then the line goes on.
            while let Some(n) = literal_len(&full) {
                if n > 25 << 20 {
                    return Err("ileti çok büyük".into());
                }
                let mut buf = vec![0u8; n];
                timeout(STEP, self.r.read_exact(&mut buf)).await.map_err(|_| "zaman aşımı")?.map_err(short)?;
                resp.lits.push(buf);
                full = line(&mut self.r).await?;
            }
            resp.untagged.push(full);
        }
    }
}

fn literal_len(l: &str) -> Option<usize> {
    let t = l.trim_end();
    let inner = t.strip_suffix('}')?;
    inner[inner.rfind('{')? + 1..].parse().ok()
}

// ---------- polling ----------

pub fn spawn(st: Shared) {
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(20)).await;
        loop {
            let c: ImapCfg = cfg_get(&st, "imap").await;
            if c.enabled && !c.host.is_empty() {
                let _ = cycle(&st).await;
            }
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    });
}

pub async fn imap_check(a: Admin, State(st): State<Shared>) -> R<Json<Value>> {
    let c: ImapCfg = cfg_get(&st, "imap").await;
    if c.host.is_empty() {
        return Err(ApiError(axum::http::StatusCode::BAD_REQUEST, "gelen posta ayarlanmamış"));
    }
    let r = cycle(&st).await;
    a.log(&st, "integration.imap_check", None, json!({ "ok": r.is_ok() })).await;
    st.hub.changed();
    Ok(Json(json!({ "ok": r.is_ok(), "processed": r.as_ref().ok(), "error": r.err() })))
}

async fn cycle(st: &Shared) -> Result<usize, String> {
    let _g = CYCLE.lock().await;
    let r = timeout(Duration::from_secs(180), poll(st)).await.unwrap_or_else(|_| Err("zaman aşımı".into()));
    let mut g = STATUS.lock().unwrap();
    let s = g.get_or_insert_with(Status::default);
    s.last_check = Some(now());
    s.error = r.as_ref().err().cloned();
    s.processed += *r.as_ref().unwrap_or(&0) as i64;
    r
}

async fn poll(st: &Shared) -> Result<usize, String> {
    let c: ImapCfg = cfg_get(st, "imap").await;
    let mut im = Imap::connect(&c).await?;
    im.run(&format!("LOGIN {} {}", quote(&c.user)?, quote(&c.password)?)).await.map_err(|_| "giriş reddedildi (kullanıcı ya da parola)".to_string())?;
    im.run(&format!("SELECT {}", quote(&c.folder)?)).await.map_err(|_| "klasör açılamadı".to_string())?;
    let found = im.run("UID SEARCH UNSEEN").await?;
    let uids: Vec<u64> = found
        .untagged
        .iter()
        .filter_map(|l| l.trim().strip_prefix("* SEARCH"))
        .flat_map(|r| r.split_whitespace().filter_map(|n| n.parse().ok()).collect::<Vec<u64>>())
        .take(20)
        .collect();
    let mut done = 0;
    let mut expunge = false;
    for uid in uids {
        let r = im.run(&format!("UID FETCH {uid} (BODY.PEEK[])")).await?;
        if let Some(raw) = r.lits.first() {
            match handle(st, raw, &c).await {
                Ok(what) => tracing::info!("gelen posta: {what}"),
                Err(e) => tracing::warn!("gelen posta işlenemedi: {e}"),
            }
        }
        done += 1;
        match c.after.as_str() {
            "delete" => {
                im.run(&format!("UID STORE {uid} +FLAGS.SILENT (\\Deleted)")).await?;
                expunge = true;
            }
            "move" if !c.move_to.is_empty() => {
                im.run(&format!("UID COPY {uid} {}", quote(&c.move_to)?)).await?;
                im.run(&format!("UID STORE {uid} +FLAGS.SILENT (\\Deleted)")).await?;
                expunge = true;
            }
            _ => {
                im.run(&format!("UID STORE {uid} +FLAGS.SILENT (\\Seen)")).await?;
            }
        }
    }
    if expunge {
        im.run("EXPUNGE").await?;
    }
    let _ = im.run("LOGOUT").await;
    Ok(done)
}

// ---------- message handling ----------

fn sender(m: &mailparse::ParsedMail) -> Option<String> {
    let v = m.headers.iter().find(|h| h.get_key().eq_ignore_ascii_case("From"))?.get_value();
    match mailparse::addrparse(&v).ok()?.first()? {
        mailparse::MailAddr::Single(s) => Some(s.addr.to_ascii_lowercase()),
        mailparse::MailAddr::Group(g) => g.addrs.first().map(|s| s.addr.to_ascii_lowercase()),
    }
}

fn find_calendar(m: &mailparse::ParsedMail) -> Option<String> {
    let name = m.ctype.params.get("name").cloned().unwrap_or_default().to_ascii_lowercase();
    if matches!(m.ctype.mimetype.as_str(), "text/calendar" | "application/ics") || name.ends_with(".ics") {
        return m.get_body_raw().ok().map(|b| String::from_utf8_lossy(&b).into_owned());
    }
    m.subparts.iter().find_map(find_calendar)
}

#[derive(PartialEq, Debug)]
enum Trust {
    /// A passing DKIM/SPF/DMARC verdict for the sender's domain: may also cancel and replace.
    Verified,
    /// Only the allowed-domain list vouches for the sender: may create new bookings, nothing more.
    ListOnly,
    No,
}

/// The From header is untrusted. Only the Authentication-Results header of our own server (`authserv_id`)
/// counts. Without `authserv_id` nothing is Verified: a sender can forge the header.
fn trust(m: &mailparse::ParsedMail, c: &ImapCfg, from: &str) -> Trust {
    let dom = from.rsplit_once('@').map(|(_, d)| d.to_ascii_lowercase()).unwrap_or_default();
    let mut results = m.headers.iter().filter(|h| h.get_key().eq_ignore_ascii_case("Authentication-Results")).map(|h| h.get_value().to_ascii_lowercase());
    let id = c.authserv_id.trim().to_ascii_lowercase();
    let chosen = if id.is_empty() {
        None
    } else {
        results.find(|r| r.split(';').next().and_then(|h| h.split_whitespace().next()) == Some(id.as_str()))
    };
    match chosen {
        Some(r) if !dom.is_empty() && header_passes(&r, &dom) => Trust::Verified,
        Some(_) => Trust::No,
        None if !c.allowed_domains.is_empty() => Trust::ListOnly,
        None => Trust::No,
    }
}

/// Each method result is checked on its own: a dkim=pass for the attacker's domain next to
/// "dmarc=fail header.from=<our domain>" must not count.
fn header_passes(r: &str, dom: &str) -> bool {
    r.split(';').any(|m| {
        let mut it = m.split_whitespace();
        let verdict = it.next().unwrap_or("");
        let props: Vec<&str> = it.collect();
        let is = |key: &str| {
            props.iter().any(|p| {
                p.strip_prefix(key).is_some_and(|v| {
                    let v = v.trim_matches(|c| matches!(c, '"' | '(' | ')'));
                    v == dom || v.rsplit_once('@').is_some_and(|(_, d)| d == dom)
                })
            })
        };
        match verdict {
            "dkim=pass" => is("header.d=") || is("header.i="),
            "spf=pass" => is("smtp.mailfrom="),
            "dmarc=pass" => is("header.from="),
            _ => false,
        }
    })
}

/// Cancel only what this sender booked: never by UID alone.
async fn cancel_own(db: &sqlx::SqlitePool, uid: &str, room: i64, from: &str) -> Result<Vec<(i64, String)>, sqlx::Error> {
    sqlx::query_as("DELETE FROM events WHERE source = 'mail' AND uid = ? AND room_id = ? AND lower(email) = lower(?) RETURNING id, title").bind(uid).bind(room).bind(from).fetch_all(db).await
}

fn allowed(c: &ImapCfg, from: &str) -> bool {
    let dom = from.rsplit_once('@').map(|(_, d)| d.to_ascii_lowercase()).unwrap_or_default();
    c.allowed_domains.iter().any(|d| *d == dom)
}

async fn handle(st: &Shared, raw: &[u8], c: &ImapCfg) -> Result<String, String> {
    let m = mailparse::parse_mail(raw).map_err(short)?;
    let from = sender(&m).ok_or("gönderen yok")?;
    let trust = trust(&m, c, &from);
    if trust == Trust::No {
        record(st, "e-posta", None, "mail.rejected", None, json!({ "from": from })).await;
        return Ok("gönderen doğrulanamadı, reddedildi".into());
    }
    if let Some(text) = find_calendar(&m) {
        // Invitations: with a domain list, only those domains; without one, any sender (the room address must be known).
        if !c.allowed_domains.is_empty() && !allowed(c, &from) {
            return Ok("davet yok sayıldı (alan adı izinli değil)".into());
        }
        return invite(st, &ics::parse(&text), &from, trust == Trust::Verified).await;
    }
    let subject = m.headers.iter().find(|h| h.get_key().eq_ignore_ascii_case("Subject")).map(|h| h.get_value()).unwrap_or_default();
    if !subject.trim().to_ascii_lowercase().starts_with("book ") {
        return Ok("ilgisiz ileti".into());
    }
    if !allowed(c, &from) {
        return Ok("rezervasyon iletisi yok sayıldı (gönderen izinli değil)".into());
    }
    let rooms: Vec<(i64, String)> = sqlx::query_as("SELECT id, name FROM rooms").fetch_all(&st.db).await.map_err(short)?;
    let Some(req) = parse_book_subject(&subject, &rooms) else {
        let _ = send(st, &from, "Booking not understood", "Use: book <room> <YYYY-MM-DD> <HH:MM>-<HH:MM> <title>", None).await;
        return Ok("rezervasyon konusu anlaşılamadı".into());
    };
    let t = clean_title(&req.title);
    let id = book_in(&st.db, &NewEvent { room: req.room, title: &t, organizer: Some(&from), start: req.start, end: req.end, source: Some("mail"), uid: None, seq: 0, email: Some(&from) })
        .await
        .map_err(|_| "rezervasyon geçersiz".to_string())?;
    let room_name = rooms.iter().find(|r| r.0 == req.room).map(|r| r.1.clone()).unwrap_or_default();
    match id {
        Some(id) => {
            crate::ws::notify_room(st, req.room).await;
            record(st, "e-posta", None, "mail.book", Some(&id.to_string()), json!({ "room": req.room, "from": from })).await;
            emit_booking(st, "booking.created", id);
            let _ = send(st, &from, &format!("Booked: {t}"), &format!("Room {room_name} is booked.\nFrom: {}\nTo: {}\n", iso(req.start), iso(req.end)), None).await;
            Ok(format!("rezerve edildi (#{id})"))
        }
        None => {
            let _ = send(st, &from, &format!("Not available: {t}"), &format!("Room {room_name} is already booked at that time."), None).await;
            Ok("oda dolu, reddedildi".into())
        }
    }
}

pub struct BookReq {
    pub room: i64,
    pub start: i64,
    pub end: i64,
    pub title: String,
}

/// `book <room name> <date> <HH:MM>-<HH:MM> <title>`; times are the server's local time.
pub fn parse_book_subject(subject: &str, rooms: &[(i64, String)]) -> Option<BookReq> {
    let rest = subject.trim().get(5..)?.trim();
    let lower = rest.to_lowercase();
    let (room, name_len) = rooms
        .iter()
        .filter(|(_, n)| {
            let n = n.to_lowercase();
            lower.starts_with(&n) && lower[n.len()..].starts_with(' ')
        })
        .max_by_key(|(_, n)| n.len())
        .map(|(i, n)| (*i, n.len()))?;
    let mut it = rest.get(name_len..)?.split_whitespace();
    let d = it.next()?;
    let date = NaiveDate::parse_from_str(d, "%Y-%m-%d").or_else(|_| NaiveDate::parse_from_str(d, "%d.%m.%Y")).ok()?;
    let (a, b) = it.next()?.split_once('-')?;
    let (a, b) = (NaiveTime::parse_from_str(a, "%H:%M").ok()?, NaiveTime::parse_from_str(b, "%H:%M").ok()?);
    let title = it.collect::<Vec<_>>().join(" ");
    let (start, end) = (ics::Zone::Local.to_utc(date.and_time(a)), ics::Zone::Local.to_utc(date.and_time(b)));
    valid_span(start, end).then(|| BookReq { room, start, end, title: if title.is_empty() { "Booking".into() } else { title } })
}

async fn invite(st: &Shared, cal: &ics::Cal, from: &str, verified: bool) -> Result<String, String> {
    let Some(e) = cal.events.iter().find(|e| e.rid.is_none()) else { return Ok("davette toplantı yok".into()) };
    // Which room is invited? The one whose address is among the attendees.
    let mut room: Option<(i64, String, String)> = None;
    for (addr, _) in &e.attendees {
        let r: Option<(i64, String)> = sqlx::query_as("SELECT id, name FROM rooms WHERE lower(email) = ?").bind(addr).fetch_optional(&st.db).await.map_err(short)?;
        if let Some((id, name)) = r {
            room = Some((id, name, addr.clone()));
            break;
        }
    }
    let Some((room, room_name, room_addr)) = room else { return Ok("davet bir oda adresine gelmemiş".into()) };
    let method = cal.method.clone().unwrap_or_else(|| "REQUEST".into());
    let uid = e.uid.clone();
    if uid.is_empty() {
        return Ok("davette UID yok".into());
    }
    if (method == "CANCEL" || e.cancelled) && !verified {
        record(st, "e-posta", None, "mail.rejected", None, json!({ "from": from, "why": "cancel needs a verified sender" })).await;
        return Ok("iptal için doğrulanmış gönderen gerekir".into());
    }
    if method == "CANCEL" || e.cancelled {
        let gone = cancel_own(&st.db, &uid, room, from).await.map_err(short)?;
        for (id, title) in &gone {
            record(st, "e-posta", None, "mail.cancel", Some(&id.to_string()), json!({ "room": room, "from": from })).await;
            emit(st, "booking.cancelled", json!({ "event": { "id": id, "title": title }, "room": { "id": room, "name": room_name } }));
        }
        if !gone.is_empty() {
            crate::ws::notify_room(st, room).await;
        }
        return Ok(format!("iptal: {} toplantı", gone.len()));
    }
    if method != "REQUEST" {
        return Ok(format!("davet yöntemi yok sayıldı: {method}"));
    }
    let known: Option<i64> = sqlx::query_scalar("SELECT MAX(seq) FROM events WHERE source = 'mail' AND uid = ? AND lower(email) = lower(?)").bind(&uid).bind(from).fetch_one(&st.db).await.map_err(short)?;
    if known.is_some() && !verified {
        record(st, "e-posta", None, "mail.rejected", None, json!({ "from": from, "why": "replace needs a verified sender" })).await;
        return Ok("güncelleme için doğrulanmış gönderen gerekir".into());
    }
    if known.is_some_and(|k| k >= e.seq) {
        return Ok("eski ya da yinelenen davet".into());
    }
    let t = now();
    let mine = ics::Cal { method: None, events: cal.events.iter().filter(|x| x.uid == uid).cloned().collect() };
    // A series is booked for the next 60 days; a single meeting may lie up to two years ahead.
    let to = t + if e.rrule.is_some() { 60 } else { 730 } * 86400;
    let occ = ics::expand(&mine, t, to);
    if occ.is_empty() {
        return Ok("geçmişte kalmış davet".into());
    }
    let who = clean_title(&e.organizer.clone().or(e.organizer_email.clone()).unwrap_or_else(|| from.to_string()));
    let reply_to = from.to_string();
    let title = clean_title(&e.summary);
    let mut tx = st.db.begin().await.map_err(short)?;
    sqlx::query("DELETE FROM events WHERE source = 'mail' AND uid = ? AND lower(email) = lower(?)").bind(&uid).bind(from).execute(&mut *tx).await.map_err(short)?;
    let mut ids = vec![];
    let mut conflict = false;
    for o in occ.iter().take(100) {
        match book_in(&mut *tx, &NewEvent { room, title: &title, organizer: Some(&who), start: o.start, end: o.end, source: Some("mail"), uid: Some(&uid), seq: e.seq, email: Some(from) }).await {
            Ok(Some(id)) => ids.push(id),
            _ => {
                conflict = true;
                break;
            }
        }
    }
    let (first_s, first_e) = (occ[0].start, occ[0].end);
    if conflict {
        tx.rollback().await.map_err(short)?;
        let ics = reply_ics(e, "DECLINED", &room_addr, &room_name, first_s, first_e);
        let r = send(st, &reply_to, &format!("Declined: {title}"), &format!("{room_name} is not available at that time."), Some(("REPLY", ics))).await;
        record(st, "e-posta", None, "mail.decline", None, json!({ "room": room, "from": from, "reply": r.is_ok() })).await;
        return Ok("oda dolu, reddedildi".into());
    }
    tx.commit().await.map_err(short)?;
    crate::ws::notify_room(st, room).await;
    for id in ids.iter().take(10) {
        record(st, "e-posta", None, "mail.book", Some(&id.to_string()), json!({ "room": room, "from": from })).await;
        emit_booking(st, if known.is_some() { "booking.updated" } else { "booking.created" }, *id);
    }
    let ics = reply_ics(e, "ACCEPTED", &room_addr, &room_name, first_s, first_e);
    let _ = send(st, &reply_to, &format!("Accepted: {title}"), &format!("{room_name} is booked for you."), Some(("REPLY", ics))).await;
    Ok(format!("{} toplantı rezerve edildi", ids.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const INVITE: &str = "From: Ayse <ayse@corp.com>\r\nTo: oda-a@corp.com\r\nSubject: Planning\r\nMIME-Version: 1.0\r\nContent-Type: multipart/alternative; boundary=\"b\"\r\n\r\n--b\r\nContent-Type: text/plain\r\n\r\nhello\r\n--b\r\nContent-Type: text/calendar; method=REQUEST; charset=UTF-8\r\n\r\nBEGIN:VCALENDAR\r\nMETHOD:REQUEST\r\nBEGIN:VEVENT\r\nUID:u1@corp\r\nSEQUENCE:2\r\nSUMMARY:Planning\r\nDTSTART:20300105T090000Z\r\nDTEND:20300105T100000Z\r\nORGANIZER;CN=Ayse:mailto:Ayse@corp.com\r\nATTENDEE;PARTSTAT=NEEDS-ACTION;CN=Room A:mailto:Oda-A@corp.com\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n--b--\r\n";

    #[test]
    fn imip_invite_is_found_and_parsed() {
        let m = mailparse::parse_mail(INVITE.as_bytes()).unwrap();
        assert_eq!(sender(&m).as_deref(), Some("ayse@corp.com"));
        let cal = ics::parse(&find_calendar(&m).unwrap());
        assert_eq!(cal.method.as_deref(), Some("REQUEST"));
        let e = &cal.events[0];
        assert_eq!((e.uid.as_str(), e.seq), ("u1@corp", 2));
        assert_eq!(e.organizer_email.as_deref(), Some("ayse@corp.com"));
        assert_eq!(e.attendees[0].0, "oda-a@corp.com");
        let r = reply_ics(e, "ACCEPTED", "oda-a@corp.com", "Room A", 1, 2);
        assert!(r.contains("METHOD:REPLY") && r.contains("PARTSTAT=ACCEPTED") && r.contains("UID:u1@corp"));
    }

    #[test]
    fn ics_attachment_is_found() {
        let raw = "From: a@b.com\r\nSubject: x\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"b\"\r\n\r\n--b\r\nContent-Type: text/plain\r\n\r\nhi\r\n--b\r\nContent-Type: application/octet-stream; name=\"invite.ics\"\r\nContent-Transfer-Encoding: base64\r\n\r\nQkVHSU46VkNBTEVOREFS\r\n--b--\r\n";
        let m = mailparse::parse_mail(raw.as_bytes()).unwrap();
        assert_eq!(find_calendar(&m).as_deref(), Some("BEGIN:VCALENDAR"));
    }

    #[test]
    fn book_subject() {
        let rooms = vec![(1, "Oda".to_string()), (2, "Oda Büyük".to_string())];
        let r = parse_book_subject("book oda büyük 2030-03-04 09:30-10:15 Haftalık toplantı", &rooms).unwrap();
        assert_eq!(r.room, 2);
        assert_eq!(r.end - r.start, 45 * 60);
        assert_eq!(r.title, "Haftalık toplantı");
        assert!(parse_book_subject("book Yok 2030-03-04 09:30-10:15 x", &rooms).is_none());
        assert!(parse_book_subject("book Oda 2030-03-04 10:00-09:00 x", &rooms).is_none());
    }

    #[tokio::test]
    async fn only_the_owner_can_cancel() {
        let dir = std::env::temp_dir().join(format!("rc-mail-{}", crate::db::random_token()));
        let db = crate::db::open(&dir).await.unwrap();
        let room: i64 = sqlx::query_scalar("INSERT INTO rooms (name, created_at) VALUES ('A', 0) RETURNING id").fetch_one(&db).await.unwrap();
        sqlx::query("INSERT INTO events (room_id, title, starts_at, ends_at, source, uid, email) VALUES (?, 'x', 1900000000, 1900003600, 'mail', 'u1', 'owner@corp.com')").bind(room).execute(&db).await.unwrap();
        assert!(cancel_own(&db, "u1", room, "evil@other.com").await.unwrap().is_empty());
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM events").fetch_one(&db).await.unwrap();
        assert_eq!(n, 1);
        assert_eq!(cancel_own(&db, "u1", room, "Owner@Corp.com").await.unwrap().len(), 1);
        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn sender_authentication() {
        let mk = |hdr: &str| format!("{hdr}From: a@corp.com\r\nSubject: x\r\n\r\nbody");
        let cfg = |d: &[&str], id: &str| ImapCfg { allowed_domains: d.iter().map(|x| x.to_string()).collect(), authserv_id: id.into(), ..Default::default() };
        let t = |raw: String, c: &ImapCfg| trust(&mailparse::parse_mail(raw.as_bytes()).unwrap(), c, "a@corp.com");
        assert_eq!(t(mk(""), &cfg(&[], "")), Trust::No, "no header, no list");
        assert_eq!(t(mk(""), &cfg(&["corp.com"], "")), Trust::ListOnly, "list only creates");
        assert_eq!(t(mk("Authentication-Results: mx; dkim=pass header.d=corp.com\r\n"), &cfg(&[], "mx")), Trust::Verified);
        assert_eq!(t(mk("Authentication-Results: mx; dkim=pass header.d=corp.com\r\n"), &cfg(&["corp.com"], "")), Trust::ListOnly, "no authserv_id: never verified");
        assert_eq!(t(mk("Authentication-Results: mx; dkim=fail header.d=corp.com; spf=none\r\n"), &cfg(&["corp.com"], "mx")), Trust::No);
        assert_eq!(t(mk("Authentication-Results: mx; dkim=pass header.d=evil.com\r\n"), &cfg(&[], "mx")), Trust::No, "pass for another domain");
        assert_eq!(t(mk("Authentication-Results: mx; dkim=pass header.d=evil.com; dmarc=fail header.from=corp.com\r\n"), &cfg(&[], "mx")), Trust::No);
    }

    #[test]
    fn authserv_id_picks_our_header() {
        let c = ImapCfg { authserv_id: "mx.corp.com".into(), ..Default::default() };
        let t = |raw: &str| trust(&mailparse::parse_mail(raw.as_bytes()).unwrap(), &c, "a@corp.com");
        let forged = "Authentication-Results: evil.example; dkim=pass header.d=corp.com\r\n";
        let ours_fail = "Authentication-Results: mx.corp.com; dkim=fail header.d=corp.com\r\n";
        let ours_pass = "Authentication-Results: mx.corp.com 1; spf=pass smtp.mailfrom=a@corp.com\r\n";
        let tail = "From: a@corp.com\r\n\r\nx";
        // A forged pass on top does not help when ours says fail, and a forged header alone is ignored.
        assert_eq!(t(&format!("{forged}{ours_fail}{tail}")), Trust::No);
        assert_eq!(t(&format!("{forged}{tail}")), Trust::No);
        // Ours is picked even when a forged one sits above it.
        assert_eq!(t(&format!("{forged}{ours_pass}{tail}")), Trust::Verified);
    }

    #[test]
    fn literal_markers() {
        assert_eq!(literal_len("* 1 FETCH (UID 4 BODY[] {342}\r\n"), Some(342));
        assert_eq!(literal_len("* SEARCH 1 2\r\n"), None);
    }
}
