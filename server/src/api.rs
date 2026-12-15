use crate::{
    audit::{self, record},
    branding, look,
    security::canonical,
    db::{self, now, random_token, sha256},
    ws::{self, notify_room},
    Shared,
};
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{
    extract::{ConnectInfo, FromRequestParts, Path, State},
    http::{header, request::Parts, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};
use tokio::sync::Semaphore;

/// Argon2 is memory-hard: bound concurrent hashes so a login flood cannot stall the hub.
static HASHING: Semaphore = Semaphore::const_new(2);

pub(crate) async fn blocking_hash<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> R<T> {
    let permit = HASHING.acquire().await.map_err(|_| ApiError(StatusCode::SERVICE_UNAVAILABLE, "meşgul"))?;
    // The permit lives in the blocking task: a cancelled request cannot free it while Argon2 still runs.
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        f()
    })
    .await.map_err(|_| ApiError(StatusCode::INTERNAL_SERVER_ERROR, "şifre işlenemedi"))
}

pub fn router(st: Shared) -> Router {
    Router::new()
        .route("/api/info", get(info))
        .route("/api/auth/status", get(auth_status))
        .route("/api/auth/setup", post(setup))
        .route("/api/auth/login", post(login))
        .route("/api/auth/logout", post(logout))
        .route("/api/auth/me", get(crate::users::me))
        .route("/api/auth/password", post(crate::users::change_password))
        .route("/api/users", get(crate::users::list).post(crate::users::create))
        .route("/api/users/{id}", patch(crate::users::update).delete(crate::users::remove))
        .route("/api/rooms", get(rooms).post(room_create))
        .route("/api/rooms/{id}", patch(room_update).delete(room_delete))
        .route("/api/rooms/{id}/events", get(events).post(event_create))
        .route("/api/events/{id}", patch(event_update).delete(event_delete))
        .route("/api/look", get(look::general_get).put(look::general_put))
        .route("/api/rooms/{id}/look", get(look::room_get).put(look::room_put))
        .route("/api/assets", post(look::asset_put).layer(axum::extract::DefaultBodyLimit::max(look::VIDEO_MAX + 4096)))
        .route("/api/assets/{id}", get(look::asset_get))
        .route("/api/devices", get(devices))
        .route("/api/devices/{id}", patch(device_update).delete(device_delete))
        .route("/api/devices/{id}/state", get(device_state))
        .route("/api/pair", post(pair))
        .route("/api/pending", get(pending))
        .route("/api/schedule", get(schedule))
        .route("/api/schedule/summary", get(schedule_summary))
        .route("/api/command", post(command))
        .route("/api/audit", get(audit::list))
        .route("/api/audit/export", get(audit::export))
        .route("/api/device/register", post(device_register))
        .route("/api/display/state", get(display_state_h))
        .route("/api/display/book", post(display_book))
        .route("/api/display/end", post(display_end))
        .route("/api/display/screenshot", post(display_screenshot).layer(axum::extract::DefaultBodyLimit::max(SHOT_MAX)))
        .route("/api/display/kiosk_exit", post(display_kiosk_exit))
        .route("/api/agent/poll", get(agent_poll))
        .route("/api/agent/handoff", post(agent_handoff))
        .route("/api/display/handoff", post(display_handoff))
        .route("/api/devices/{id}/screenshot", get(device_screenshot))
        .route("/api/settings", get(branding::settings_get).put(branding::settings_put))
        .route("/api/system/network", get(crate::system::network))
        .route("/api/system/info", get(crate::system::info))
        .route("/api/backup", get(crate::system::backup))
        .route("/api/branding/logo", get(branding::logo_get).put(branding::logo_put).delete(branding::logo_delete))
        .route("/ws/device", get(ws::device_ws))
        .route("/ws/admin", get(ws::admin_ws))
        .with_state(st.clone())
        .merge(crate::integrations::router(st))
}

// ---------- errors ----------

pub struct ApiError(pub StatusCode, pub &'static str);
pub type R<T> = Result<T, ApiError>;

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}
impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        if e.as_database_error().is_some_and(|d| d.is_foreign_key_violation()) {
            return bad("geçersiz oda");
        }
        tracing::error!("db: {e}");
        ApiError(StatusCode::INTERNAL_SERVER_ERROR, "veritabanı hatası")
    }
}
pub fn bad(msg: &'static str) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, msg)
}
const UNAUTHORIZED: ApiError = ApiError(StatusCode::UNAUTHORIZED, "oturum gerekli");
const NOT_FOUND: ApiError = ApiError(StatusCode::NOT_FOUND, "bulunamadı");

// ---------- auth extractors ----------

/// A logged-in administrator. Carries the client address for the audit trail.
pub struct Admin {
    pub ip: Option<IpAddr>,
    pub user_id: i64,
    pub username: String,
    pub display_name: Option<String>,
    pub role: String,
}

fn client_ip(parts: &Parts) -> Option<IpAddr> {
    parts.extensions.get::<ConnectInfo<SocketAddr>>().map(|c| canonical(c.0.ip()))
}

impl FromRequestParts<Shared> for Admin {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, st: &Shared) -> R<Self> {
        match session_user(st, &parts.headers).await? {
            Some(u) => Ok(Admin { ip: client_ip(parts), user_id: u.id, username: u.username, display_name: u.display_name, role: u.role }),
            None => Err(UNAUTHORIZED),
        }
    }
}

impl Admin {
    pub async fn log(&self, st: &Shared, action: &str, target: Option<&str>, detail: Value) {
        record(st, &self.username, self.ip, action, target, detail).await
    }
}

/// Per-IP throttle for unauthenticated endpoints. The first refusal per window is audited.
async fn limit(st: &Shared, ip: IpAddr, bucket: &'static str, max: u32, secs: u64) -> R<()> {
    if st.limiter.hit(ip, bucket, max, Duration::from_secs(secs)) {
        return Ok(());
    }
    if st.limiter.hit(ip, "rate-log", 1, Duration::from_secs(600)) {
        record(st, "anon", Some(ip), "security.rate_limited", None, json!({ "endpoint": bucket })).await;
    }
    Err(ApiError(StatusCode::TOO_MANY_REQUESTS, "çok fazla deneme, biraz bekleyin"))
}

#[derive(sqlx::FromRow)]
pub struct SessionUser {
    pub id: i64,
    pub username: String,
    pub display_name: Option<String>,
    pub role: String,
}

/// The person behind the session cookie; None when there is no valid session or the account is off.
pub async fn session_user(st: &Shared, h: &HeaderMap) -> R<Option<SessionUser>> {
    let Some(t) = cookie(h, "rc_session") else { return Ok(None) };
    let u = sqlx::query_as(
        "SELECT u.id, u.username, u.display_name, u.role FROM sessions s JOIN users u ON u.id = s.user_id
         WHERE s.token_hash = ? AND s.expires_at > ? AND u.active = 1",
    )
    .bind(sha256(&t))
    .bind(now())
    .fetch_optional(&st.db)
    .await?;
    Ok(u)
}

pub async fn session_valid(st: &Shared, h: &HeaderMap) -> R<bool> {
    Ok(session_user(st, h).await?.is_some())
}

fn cookie(h: &HeaderMap, name: &str) -> Option<String> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.to_string())
}

/// A display authenticated by its bearer token.
pub struct Device {
    id: String,
    name: String,
    ip: Option<IpAddr>,
}

impl FromRequestParts<Shared> for Device {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, st: &Shared) -> R<Self> {
        let t = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or(UNAUTHORIZED)?;
        let row: Option<(String, String)> = sqlx::query_as("SELECT id, name FROM devices WHERE token_hash = ?")
            .bind(sha256(t))
            .fetch_optional(&st.db)
            .await?;
        let (id, name) = row.ok_or(UNAUTHORIZED)?;
        Ok(Device { id, name, ip: client_ip(parts) })
    }
}

// ---------- auth ----------

// Public: the login page shows the company name and logo, as every door screen already does.
async fn info(State(st): State<Shared>) -> R<Json<Value>> {
    let b = crate::branding::payload(&st).await?;
    Ok(Json(json!({
        "name": "Roomcrow", "version": crate::VERSION, "tls": st.tls, "pin": st.pin,
        "company": b["company"], "logo": b["logo"],
    })))
}

async fn auth_status(State(st): State<Shared>, h: HeaderMap) -> R<Json<Value>> {
    let setup_needed = st.setup_code.lock().unwrap().is_some();
    Ok(Json(json!({ "setup_needed": setup_needed, "logged_in": session_valid(&st, &h).await? })))
}

#[derive(Deserialize)]
struct SetupReq {
    code: String,
    password: String,
    #[serde(default)]
    username: Option<String>,
}

async fn setup(State(st): State<Shared>, ConnectInfo(addr): ConnectInfo<SocketAddr>, Json(r): Json<SetupReq>) -> R<Response> {
    let ip = canonical(addr.ip());
    limit(&st, ip, "setup", 10, 300).await?;
    if r.password.chars().count() < 8 {
        return Err(bad("şifre en az 8 karakter olmalı"));
    }
    // The code stays in place until the admin row exists; the single-row table decides a race.
    let code = st.setup_code.lock().unwrap().clone();
    match code {
        None => return Err(ApiError(StatusCode::CONFLICT, "kurulum zaten tamamlandı")),
        Some(c) if c != r.code.trim().to_uppercase() => {
            record(&st, "anon", Some(ip), "auth.setup_failed", None, Value::Null).await;
            tokio::time::sleep(Duration::from_millis(800)).await;
            return Err(ApiError(StatusCode::FORBIDDEN, "kurulum kodu yanlış"));
        }
        Some(_) => {}
    }
    let username = crate::users::clean_username(r.username.as_deref().filter(|u| !u.trim().is_empty()).unwrap_or("admin"))?;
    let hash = crate::users::hash(r.password).await?;
    let inserted: Option<i64> = sqlx::query_scalar(
        "INSERT INTO users (username, display_name, password_hash, role, created_at)
         SELECT ?1, ?1, ?2, 'owner', ?3 WHERE NOT EXISTS (SELECT 1 FROM users) RETURNING id",
    )
    .bind(&username)
    .bind(hash)
    .bind(now())
    .fetch_optional(&st.db)
    .await?;
    let Some(user_id) = inserted else {
        return Err(ApiError(StatusCode::CONFLICT, "kurulum zaten tamamlandı"));
    };
    *st.setup_code.lock().unwrap() = None;
    let _ = std::fs::remove_file(st.data_dir.join("setup-code.txt"));
    record(&st, &username, Some(ip), "auth.setup", None, Value::Null).await;
    new_session(&st, user_id).await
}

#[derive(Deserialize)]
struct LoginReq {
    password: String,
    #[serde(default)]
    username: Option<String>,
}

async fn login(State(st): State<Shared>, ConnectInfo(addr): ConnectInfo<SocketAddr>, Json(r): Json<LoginReq>) -> R<Response> {
    let ip = canonical(addr.ip());
    limit(&st, ip, "login", 10, 300).await?;
    // Without a user name the only active account is meant (older clients, single-user setups).
    let row: Option<(i64, String, String)> = match r.username.as_deref().map(str::trim).filter(|u| !u.is_empty()) {
        Some(u) => sqlx::query_as("SELECT id, username, password_hash FROM users WHERE username = ? AND active = 1").bind(u).fetch_optional(&st.db).await?,
        None => {
            let mut all: Vec<(i64, String, String)> = sqlx::query_as("SELECT id, username, password_hash FROM users WHERE active = 1 LIMIT 2").fetch_all(&st.db).await?;
            if all.len() == 1 { all.pop() } else { None }
        }
    };
    let found = row.clone();
    let ok = match row {
        Some((_, _, h)) => crate::users::verify(h, r.password).await?,
        None => false,
    };
    let Some((user_id, username, _)) = found.filter(|_| ok) else {
        record(&st, "anon", Some(ip), "auth.login_failed", None, Value::Null).await;
        // Slows password guessing from the LAN.
        tokio::time::sleep(Duration::from_millis(800)).await;
        return Err(ApiError(StatusCode::UNAUTHORIZED, "kullanıcı adı ya da şifre yanlış"));
    };
    sqlx::query("UPDATE users SET last_login = ? WHERE id = ?").bind(now()).bind(user_id).execute(&st.db).await?;
    record(&st, &username, Some(ip), "auth.login", None, Value::Null).await;
    new_session(&st, user_id).await
}

async fn new_session(st: &Shared, user_id: i64) -> R<Response> {
    let t = random_token();
    let days = branding::session_days(&st.db).await?;
    sqlx::query("DELETE FROM sessions WHERE expires_at < ?").bind(now()).execute(&st.db).await?;
    sqlx::query("INSERT INTO sessions (token_hash, expires_at, user_id) VALUES (?, ?, ?)")
        .bind(sha256(&t))
        .bind(now() + days * 86400)
        .bind(user_id)
        .execute(&st.db)
        .await?;
    // Always Secure: TLS here, or a TLS proxy in front (--no-tls). Browsers still accept it on http://localhost.
    let c = format!("rc_session={t}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}; Secure", days * 86400);
    Ok(([(header::SET_COOKIE, c)], Json(json!({ "ok": true }))).into_response())
}

async fn logout(State(st): State<Shared>, ConnectInfo(addr): ConnectInfo<SocketAddr>, h: HeaderMap) -> R<Response> {
    if let Some(t) = cookie(&h, "rc_session") {
        let who = session_user(&st, &h).await?;
        let n = sqlx::query("DELETE FROM sessions WHERE token_hash = ?").bind(sha256(&t)).execute(&st.db).await?.rows_affected();
        if n > 0 {
            record(&st, who.as_ref().map_or("?", |u| u.username.as_str()), Some(canonical(addr.ip())), "auth.logout", None, Value::Null).await;
        }
    }
    let c = "rc_session=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0";
    Ok(([(header::SET_COOKIE, c)], Json(json!({ "ok": true }))).into_response())
}

// ---------- rooms ----------

#[derive(Serialize, sqlx::FromRow)]
struct Room {
    id: i64,
    name: String,
    capacity: Option<i64>,
    floor: Option<String>,
    #[serde(serialize_with = "raw_arr")]
    wayfinding: Option<String>,
    #[serde(serialize_with = "raw_arr")]
    default_notices: Option<String>,
}

const ROOM_COLS: &str = "id, name, capacity, floor, wayfinding, default_notices";

#[derive(Deserialize)]
struct RoomReq {
    name: String,
    capacity: Option<i64>,
    #[serde(default)]
    floor: Option<String>,
    /// Absent = unchanged.
    #[serde(default)]
    wayfinding: Option<Vec<crate::presets::Way>>,
    #[serde(default)]
    default_notices: Option<Vec<String>>,
}

fn clean_floor(f: &Option<String>) -> Option<String> {
    f.as_deref().map(|s| s.trim().chars().take(40).collect::<String>()).filter(|s| !s.is_empty())
}

/// Wayfinding and default notices as JSON text; outer None = not sent, leave the column alone.
#[allow(clippy::type_complexity)]
fn room_extras(r: &RoomReq) -> R<(Option<Option<String>>, Option<Option<String>>)> {
    let way = r.wayfinding.as_deref().map(crate::presets::wayfinding).transpose()?;
    let defaults = r.default_notices.as_deref().map(crate::presets::notices).transpose()?;
    Ok((way, defaults))
}

fn clean_name(s: &str) -> R<String> {
    let s = s.trim();
    if s.is_empty() || s.chars().count() > 80 {
        return Err(bad("ad 1–80 karakter olmalı"));
    }
    Ok(s.to_string())
}

async fn rooms(_: Admin, State(st): State<Shared>) -> R<Json<Vec<Room>>> {
    let rows = sqlx::query_as(&format!("SELECT {ROOM_COLS} FROM rooms ORDER BY floor COLLATE NOCASE, name COLLATE NOCASE")).fetch_all(&st.db).await?;
    Ok(Json(rows))
}

async fn room_create(a: Admin, State(st): State<Shared>, Json(r): Json<RoomReq>) -> R<Json<Value>> {
    let name = clean_name(&r.name)?;
    let (way, defaults) = room_extras(&r)?;
    let id: i64 = sqlx::query_scalar("INSERT INTO rooms (name, capacity, floor, created_at, wayfinding, default_notices) VALUES (?, ?, ?, ?, ?, ?) RETURNING id")
        .bind(&name)
        .bind(r.capacity.filter(|c| *c > 0))
        .bind(clean_floor(&r.floor))
        .bind(now())
        .bind(way.flatten())
        .bind(defaults.flatten())
        .fetch_one(&st.db)
        .await?;
    a.log(&st, "room.create", Some(&id.to_string()), json!({ "name": name, "capacity": r.capacity })).await;
    st.hub.changed();
    Ok(Json(json!({ "id": id })))
}

async fn room_update(a: Admin, State(st): State<Shared>, Path(id): Path<i64>, Json(r): Json<RoomReq>) -> R<Json<Value>> {
    let (way, defaults) = room_extras(&r)?;
    let n = sqlx::query(
        "UPDATE rooms SET name = ?1, capacity = ?2, floor = ?3,
           wayfinding = CASE WHEN ?4 THEN ?5 ELSE wayfinding END, default_notices = CASE WHEN ?6 THEN ?7 ELSE default_notices END WHERE id = ?8",
    )
        .bind(clean_name(&r.name)?)
        .bind(r.capacity.filter(|c| *c > 0))
        .bind(clean_floor(&r.floor))
        .bind(way.is_some())
        .bind(way.flatten())
        .bind(defaults.is_some())
        .bind(defaults.flatten())
        .bind(id)
        .execute(&st.db)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(NOT_FOUND);
    }
    a.log(&st, "room.update", Some(&id.to_string()), json!({ "name": r.name.trim(), "capacity": r.capacity })).await;
    notify_room(&st, id).await;
    Ok(Json(json!({ "ok": true })))
}

async fn room_delete(a: Admin, State(st): State<Shared>, Path(id): Path<i64>) -> R<Json<Value>> {
    // Notify first: ON DELETE SET NULL detaches the devices afterwards.
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM devices WHERE room_id = ?").bind(id).fetch_all(&st.db).await?;
    let name: Option<String> = sqlx::query_scalar("DELETE FROM rooms WHERE id = ? RETURNING name").bind(id).fetch_optional(&st.db).await?;
    let name = name.ok_or(NOT_FOUND)?;
    a.log(&st, "room.delete", Some(&id.to_string()), json!({ "name": name })).await;
    for d in ids {
        st.hub.send(&d, &json!({ "t": "refresh" }));
    }
    st.hub.changed();
    Ok(Json(json!({ "ok": true })))
}

// ---------- events ----------

const EVENT_COLS: &str = "id, title, organizer, starts_at, ends_at, logo, agenda, speakers, notices, classification, show_agenda, timeline, notice_note, wifi";

#[derive(Serialize, sqlx::FromRow)]
struct Event {
    id: i64,
    title: String,
    organizer: Option<String>,
    starts_at: i64,
    ends_at: i64,
    logo: Option<i64>,
    #[serde(serialize_with = "raw_json")]
    agenda: Option<String>,
    #[serde(serialize_with = "raw_arr")]
    speakers: Option<String>,
    #[serde(serialize_with = "raw_arr")]
    notices: Option<String>,
    classification: Option<String>,
    show_agenda: bool,
    /// Clock-time programme [{t, title}] (the door "agenda"; `agenda` above is the timed speaker slots).
    #[serde(serialize_with = "raw_arr")]
    timeline: Option<String>,
    notice_note: Option<String>,
    /// Extra guest network shown for this meeting (settings `wifi_extra` id); None = the default network.
    wifi: Option<String>,
}

/// Like `raw_json` but an empty column is `[]`.
fn raw_arr<S: serde::Serializer>(v: &Option<String>, s: S) -> Result<S::Ok, S::Error> {
    v.as_deref().and_then(|t| serde_json::from_str::<Value>(t).ok()).unwrap_or(json!([])).serialize(s)
}

/// Agenda is stored as JSON text and sent as JSON.
fn raw_json<S: serde::Serializer>(v: &Option<String>, s: S) -> Result<S::Ok, S::Error> {
    v.as_deref().and_then(|t| serde_json::from_str::<Value>(t).ok()).serialize(s)
}

/// One item of the meeting's flow: a talk (speaker) or a break, catering or other notice kind.
/// With `from`/`to` (HH:MM) it runs at those times; without, items run back to back from the start for `m` minutes.
#[derive(Serialize, Deserialize)]
struct Slot {
    m: i64,
    #[serde(default)]
    who: String,
    #[serde(default)]
    topic: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    to: Option<String>,
    /// None = talk; otherwise a notice key ("break", "catering", "x_...").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kind: Option<String>,
}

#[derive(Deserialize)]
struct EventReq {
    title: String,
    organizer: Option<String>,
    starts_at: i64,
    ends_at: i64,
    #[serde(default)]
    logo: Option<i64>,
    #[serde(default)]
    agenda: Option<Vec<Slot>>,
    // Notice fields: absent = unchanged; empty list / "" = cleared.
    #[serde(default)]
    speakers: Option<Vec<String>>,
    #[serde(default)]
    notices: Option<Vec<String>>,
    #[serde(default)]
    classification: Option<String>,
    #[serde(default)]
    show_agenda: Option<bool>,
    #[serde(default)]
    timeline: Option<Vec<crate::presets::TimelineItem>>,
    #[serde(default)]
    notice_note: Option<String>,
    /// Absent = unchanged; "" = the default network.
    #[serde(default)]
    wifi: Option<String>,
}

type Col = Option<Option<String>>;
struct NoticeCols {
    speakers: Col,
    notices: Col,
    classification: Col,
    timeline: Col,
    note: Col,
    wifi: Col,
}

fn notice_cols(r: &EventReq) -> R<NoticeCols> {
    use crate::presets as p;
    Ok(NoticeCols {
        speakers: r.speakers.as_deref().map(p::speakers).transpose()?,
        notices: r.notices.as_deref().map(p::notices).transpose()?,
        classification: r.classification.as_deref().map(p::classification).transpose()?,
        timeline: r.timeline.as_deref().map(p::timeline).transpose()?,
        note: r.notice_note.as_deref().map(p::note).transpose()?,
        wifi: r.wifi.as_deref().map(p::wifi_id).transpose()?,
    })
}

async fn write_notice_cols(st: &Shared, id: i64, c: NoticeCols, show: Option<bool>) -> R<()> {
    sqlx::query(
        "UPDATE events SET speakers = CASE WHEN ?2 THEN ?3 ELSE speakers END, notices = CASE WHEN ?4 THEN ?5 ELSE notices END,
           classification = CASE WHEN ?6 THEN ?7 ELSE classification END, show_agenda = COALESCE(?8, show_agenda),
           timeline = CASE WHEN ?9 THEN ?10 ELSE timeline END, notice_note = CASE WHEN ?11 THEN ?12 ELSE notice_note END,
           wifi = CASE WHEN ?13 THEN ?14 ELSE wifi END WHERE id = ?1",
    )
    .bind(id)
    .bind(c.speakers.is_some())
    .bind(c.speakers.flatten())
    .bind(c.notices.is_some())
    .bind(c.notices.flatten())
    .bind(c.classification.is_some())
    .bind(c.classification.flatten())
    .bind(show)
    .bind(c.timeline.is_some())
    .bind(c.timeline.flatten())
    .bind(c.note.is_some())
    .bind(c.note.flatten())
    .bind(c.wifi.is_some())
    .bind(c.wifi.flatten())
    .execute(&st.db)
    .await?;
    Ok(())
}

/// Validated optional fields of an event: organizer, logo, agenda as JSON text.
async fn event_extras(st: &Shared, r: &EventReq) -> R<(Option<String>, Option<i64>, Option<String>)> {
    let organizer = r.organizer.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(clean_name).transpose()?;
    if let Some(id) = r.logo {
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM assets WHERE id = ?").bind(id).fetch_one(&st.db).await?;
        if n == 0 {
            return Err(bad("görsel bulunamadı"));
        }
    }
    let agenda = match &r.agenda {
        Some(slots) if !slots.is_empty() => {
            if slots.len() > 20 {
                return Err(bad("en fazla 20 akış maddesi"));
            }
            let mut clean = Vec::with_capacity(slots.len());
            for s in slots {
                let topic = s.topic.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(clean_name).transpose()?;
                let kind = s.kind.as_deref().filter(|k| *k != "talk").map(crate::presets::flow_kind).transpose()?;
                let who = s.who.trim();
                let who = if kind.is_none() || !who.is_empty() { clean_name(who)? } else { String::new() };
                let (from, to, m) = match (&s.from, &s.to) {
                    (Some(f), Some(t)) => (Some(f.clone()), Some(t.clone()), crate::presets::span(f, t)?),
                    (None, None) => (None, None, s.m),
                    _ => return Err(bad("başlangıç ve bitiş saati birlikte verilmeli")),
                };
                if !(1..=600).contains(&m) {
                    return Err(bad("konuşma süresi 1–600 dakika olmalı"));
                }
                clean.push(Slot { m, who, topic, from, to, kind });
            }
            Some(serde_json::to_string(&clean).unwrap_or_default())
        }
        _ => None,
    };
    Ok((organizer, r.logo, agenda))
}

async fn events(_: Admin, State(st): State<Shared>, Path(room): Path<i64>) -> R<Json<Vec<Event>>> {
    let rows = sqlx::query_as(
        &format!("SELECT {EVENT_COLS} FROM events WHERE room_id = ? AND ends_at > ? ORDER BY starts_at LIMIT 500"),
    )
    .bind(room)
    .bind(now() - 86400)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

/// Inserts unless the slot overlaps an existing event in the room.
/// `extra` is the optional logo and agenda (JSON text), written in the same statement.
async fn insert_event(st: &Shared, room: i64, title: &str, organizer: Option<&str>, start: i64, end: i64, extra: (Option<i64>, Option<&str>)) -> R<i64> {
    // 2000-01-01 .. 2100-01-01 keeps arithmetic and JS dates safe.
    let in_range = |t: i64| (946_684_800..4_102_444_800).contains(&t);
    if !in_range(start) || !in_range(end) || end <= start || end - start > 24 * 3600 {
        return Err(bad("bitiş başlangıçtan sonra ve en fazla 24 saat içinde olmalı"));
    }
    // One statement, so two simultaneous bookings cannot both pass the overlap check.
    let id: Option<i64> = sqlx::query_scalar(
        "INSERT INTO events (room_id, title, organizer, starts_at, ends_at, logo, agenda)
         SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7
         WHERE EXISTS (SELECT 1 FROM rooms WHERE id = ?1)
           AND NOT EXISTS (SELECT 1 FROM events WHERE room_id = ?1 AND starts_at < ?5 AND ends_at > ?4)
         RETURNING id",
    )
    .bind(room)
    .bind(title)
    .bind(organizer)
    .bind(start)
    .bind(end)
    .bind(extra.0)
    .bind(extra.1)
    .fetch_optional(&st.db)
    .await?;
    let id = id.ok_or(ApiError(StatusCode::CONFLICT, "bu saatte oda dolu"))?;
    notify_room(st, room).await;
    Ok(id)
}

async fn event_create(a: Admin, State(st): State<Shared>, Path(room): Path<i64>, Json(r): Json<EventReq>) -> R<Json<Value>> {
    let title = clean_name(&r.title)?;
    let (organizer, logo, agenda) = event_extras(&st, &r).await?;
    let cols = notice_cols(&r)?;
    let id = insert_event(&st, room, &title, organizer.as_deref(), r.starts_at, r.ends_at, (logo, agenda.as_deref())).await?;
    write_notice_cols(&st, id, cols, r.show_agenda).await?;
    notify_room(&st, room).await;
    let detail = json!({ "room": room, "title": title, "starts_at": r.starts_at, "ends_at": r.ends_at });
    a.log(&st, "event.create", Some(&id.to_string()), detail).await;
    crate::integrations::emit_booking(&st, "booking.created", id);
    Ok(Json(json!({ "id": id })))
}

async fn event_update(a: Admin, State(st): State<Shared>, Path(id): Path<i64>, Json(r): Json<EventReq>) -> R<Json<Value>> {
    let title = clean_name(&r.title)?;
    let (organizer, logo, agenda) = event_extras(&st, &r).await?;
    let cols = notice_cols(&r)?;
    let (start, end) = (r.starts_at, r.ends_at);
    let in_range = |t: i64| (946_684_800..4_102_444_800).contains(&t);
    if !in_range(start) || !in_range(end) || end <= start || end - start > 24 * 3600 {
        return Err(bad("bitiş başlangıçtan sonra ve en fazla 24 saat içinde olmalı"));
    }
    // Same overlap rule as a new meeting, ignoring the meeting itself.
    let room: Option<i64> = sqlx::query_scalar(
        "UPDATE events SET title = ?2, organizer = ?3, starts_at = ?4, ends_at = ?5, logo = ?6, agenda = ?7
         WHERE id = ?1 AND NOT EXISTS (SELECT 1 FROM events o WHERE o.room_id = events.room_id AND o.id <> ?1
                                      AND o.starts_at < ?5 AND o.ends_at > ?4)
         RETURNING room_id",
    )
    .bind(id)
    .bind(&title)
    .bind(&organizer)
    .bind(start)
    .bind(end)
    .bind(logo)
    .bind(&agenda)
    .fetch_optional(&st.db)
    .await?;
    let room = match room {
        Some(r) => r,
        None => {
            let exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM events WHERE id = ?").bind(id).fetch_one(&st.db).await?;
            return Err(if exists == 0 { NOT_FOUND } else { ApiError(StatusCode::CONFLICT, "bu saatte oda dolu") });
        }
    };
    write_notice_cols(&st, id, cols, r.show_agenda).await?;
    let detail = json!({ "room": room, "title": title, "starts_at": start, "ends_at": end });
    a.log(&st, "event.update", Some(&id.to_string()), detail).await;
    notify_room(&st, room).await;
    crate::integrations::emit_booking(&st, "booking.updated", id);
    Ok(Json(json!({ "ok": true })))
}

async fn event_delete(a: Admin, State(st): State<Shared>, Path(id): Path<i64>) -> R<Json<Value>> {
    let row: Option<(i64, String)> =
        sqlx::query_as("DELETE FROM events WHERE id = ? RETURNING room_id, title").bind(id).fetch_optional(&st.db).await?;
    let (room, title) = row.ok_or(NOT_FOUND)?;
    a.log(&st, "event.delete", Some(&id.to_string()), json!({ "room": room, "title": title })).await;
    notify_room(&st, room).await;
    crate::integrations::emit(&st, "booking.cancelled", json!({ "event": { "id": id, "title": title }, "room": { "id": room } }));
    Ok(Json(json!({ "ok": true })))
}

// ---------- devices (admin) ----------

#[derive(Serialize, sqlx::FromRow)]
struct DeviceRow {
    id: String,
    name: String,
    platform: String,
    room_id: Option<i64>,
    room_name: Option<String>,
    last_seen: Option<i64>,
    override_msg: Option<String>,
    /// Last health report as JSON text (see ws::Health).
    health: Option<String>,
    connected_at: Option<i64>,
    reconnects_24h: i64,
    errors_24h: i64,
    #[sqlx(skip)]
    online: bool,
    #[sqlx(skip)]
    rtt_ms: Option<u32>,
    /// A `roomcrow --screen` agent is polling for this screen (Linux/Windows native commands).
    #[sqlx(skip)]
    agent: bool,
}

async fn devices(_: Admin, State(st): State<Shared>) -> R<Json<Vec<DeviceRow>>> {
    let mut rows: Vec<DeviceRow> = sqlx::query_as(
        "SELECT d.id, d.name, d.platform, d.room_id, r.name AS room_name, d.last_seen, d.override_msg, d.health, d.connected_at,
           (SELECT COUNT(*) FROM audit a WHERE a.target = d.id AND a.action = 'device.disconnect' AND a.ts > ?1) AS reconnects_24h,
           (SELECT COUNT(*) FROM audit a WHERE a.target = d.id AND a.action = 'device.error' AND a.ts > ?1) AS errors_24h
         FROM devices d LEFT JOIN rooms r ON r.id = d.room_id WHERE d.paired = 1 ORDER BY d.name COLLATE NOCASE",
    )
    .bind(now() - 86400)
    .fetch_all(&st.db)
    .await?;
    let rtt = st.hub.rtt.lock().unwrap().clone();
    for d in &mut rows {
        d.online = st.hub.online(&d.id);
        d.rtt_ms = rtt.get(&d.id).copied();
        d.agent = st.hub.agent_online(&d.id);
    }
    Ok(Json(rows))
}

/// Partial update: `{"name": ..}` and/or `{"room_id": n | null}`. Absent keys stay unchanged.
async fn device_update(a: Admin, State(st): State<Shared>, Path(id): Path<String>, Json(r): Json<Value>) -> R<Json<Value>> {
    let name = match r.get("name") {
        Some(v) => Some(clean_name(v.as_str().ok_or(bad("ad metin olmalı"))?)?),
        None => None,
    };
    let room = match r.get("room_id") {
        Some(Value::Null) => Some(None),
        Some(v) => Some(Some(v.as_i64().ok_or(bad("geçersiz oda"))?)),
        None => None,
    };
    let n = sqlx::query(
        "UPDATE devices SET name = COALESCE(?1, name), room_id = CASE WHEN ?2 THEN ?3 ELSE room_id END
         WHERE id = ?4 AND paired = 1",
    )
    .bind(name)
    .bind(room.is_some())
    .bind(room.flatten())
    .bind(&id)
    .execute(&st.db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(NOT_FOUND);
    }
    a.log(&st, "device.update", Some(&id), json!({ "name": r.get("name"), "room_id": r.get("room_id") })).await;
    st.hub.send(&id, &json!({ "t": "refresh" }));
    st.hub.changed();
    Ok(Json(json!({ "ok": true })))
}

async fn device_delete(a: Admin, State(st): State<Shared>, Path(id): Path<String>) -> R<Json<Value>> {
    let name: Option<String> = sqlx::query_scalar("DELETE FROM devices WHERE id = ? RETURNING name").bind(&id).fetch_optional(&st.db).await?;
    let name = name.ok_or(NOT_FOUND)?;
    a.log(&st, "device.unpair", Some(&id), json!({ "name": name })).await;
    st.hub.send(&id, &json!({ "t": "unpaired" }));
    st.hub.kick(&id);
    st.hub.agent_forget(&id);
    st.hub.changed();
    Ok(Json(json!({ "ok": true })))
}

/// Same payload the display renders: the panel draws its live preview from it.
async fn device_state(_: Admin, State(st): State<Shared>, Path(id): Path<String>) -> R<Json<Value>> {
    display_state(&st, &id).await.map(Json)
}

#[derive(Deserialize)]
struct PairReq {
    code: String,
    name: Option<String>,
    room_id: Option<i64>,
}

async fn pair(a: Admin, State(st): State<Shared>, Json(r): Json<PairReq>) -> R<Json<Value>> {
    let code: String = r.code.chars().filter(char::is_ascii_digit).collect();
    let name = r.name.as_deref().map(clean_name).transpose()?;
    // Consumes the code atomically: a second request with the same code finds nothing.
    let id: Option<String> = sqlx::query_scalar(
        "UPDATE devices SET paired = 1, pairing_code = NULL, pairing_expires = NULL, name = COALESCE(?1, name), room_id = ?2
         WHERE id = (SELECT id FROM devices WHERE paired = 0 AND pairing_code = ?3 AND pairing_expires > ?4 LIMIT 1)
         RETURNING id",
    )
    .bind(name)
    .bind(r.room_id)
    .bind(&code)
    .bind(now())
    .fetch_optional(&st.db)
    .await?;
    let id = match id {
        Some(id) => id,
        None => {
            a.log(&st, "device.pair_failed", None, Value::Null).await;
            return Err(ApiError(StatusCode::NOT_FOUND, "kod bulunamadı ya da süresi doldu"));
        }
    };
    a.log(&st, "device.pair", Some(&id), json!({ "name": r.name, "room_id": r.room_id })).await;
    st.hub.send(&id, &json!({ "t": "paired" }));
    // The queued message is still delivered; the screen then reconnects as a paired device.
    st.hub.kick(&id);
    st.hub.changed();
    Ok(Json(json!({ "id": id })))
}

/// Screens showing a pairing code right now, so the panel can offer them with one click.
#[derive(Serialize, sqlx::FromRow)]
struct Pending {
    id: String,
    platform: String,
    code: String,
    expires: i64,
    created_at: i64,
}

async fn pending(_: Admin, State(st): State<Shared>) -> R<Json<Vec<Pending>>> {
    let rows = sqlx::query_as(
        "SELECT id, platform, pairing_code AS code, pairing_expires AS expires, created_at FROM devices
         WHERE paired = 0 AND pairing_code IS NOT NULL AND pairing_expires > ? ORDER BY created_at DESC LIMIT 50",
    )
    .bind(now())
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
struct ScheduleQ {
    from: i64,
    to: i64,
}

#[derive(Serialize, sqlx::FromRow)]
struct ScheduleEvent {
    room_id: i64,
    #[sqlx(flatten)]
    #[serde(flatten)]
    ev: Event,
}

#[derive(Deserialize)]
struct SummaryQ {
    from: i64,
    to: i64,
    /// Minutes east of UTC of the viewer; decides which calendar day a meeting falls on.
    #[serde(default)]
    tz_offset_min: i64,
}

#[derive(Serialize, sqlx::FromRow)]
struct SummaryRow {
    day: String,
    room_id: i64,
    n: i64,
    minutes: i64,
}

/// Meetings per day and room (by the viewer's local date), for the year heat-map.
async fn schedule_summary(_: Admin, State(st): State<Shared>, axum::extract::Query(q): axum::extract::Query<SummaryQ>) -> R<Json<Vec<SummaryRow>>> {
    if q.to <= q.from || q.to - q.from > 400 * 86400 || q.tz_offset_min.abs() > 24 * 60 {
        return Err(bad("geçersiz aralık"));
    }
    let rows = sqlx::query_as(
        "SELECT date(starts_at + ?3 * 60, 'unixepoch') AS day, room_id, COUNT(*) AS n, CAST(SUM(ends_at - starts_at) / 60 AS INTEGER) AS minutes
         FROM events WHERE starts_at >= ?1 AND starts_at < ?2 GROUP BY day, room_id ORDER BY day",
    )
    .bind(q.from)
    .bind(q.to)
    .bind(q.tz_offset_min)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

/// Every room's meetings in a window (at most 400 days, 5000 rows), for the calendar views.
async fn schedule(_: Admin, State(st): State<Shared>, axum::extract::Query(q): axum::extract::Query<ScheduleQ>) -> R<Json<Vec<ScheduleEvent>>> {
    if q.to <= q.from || q.to - q.from > 400 * 86400 {
        return Err(bad("bitiş başlangıçtan sonra ve en fazla 400 gün içinde olmalı"));
    }
    let rows = sqlx::query_as(&format!("SELECT room_id, {EVENT_COLS} FROM events WHERE starts_at < ?2 AND ends_at > ?1 ORDER BY starts_at LIMIT 5000"))
        .bind(q.from)
        .bind(q.to)
        .fetch_all(&st.db)
        .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
struct CommandReq {
    /// None = every paired device
    targets: Option<Vec<String>>,
    cmd: String,
    arg: Option<Value>,
}

const COMMANDS: &[&str] = &[
    "reload", "clear_cache", "brightness", "volume", "mute", "sleep", "wake", "reboot", "override", "clear_override",
    "screenshot", "restart_app", "exit_kiosk",
];
/// Handled by the native side: the Android app (through the page) or a `--screen` agent.
const NATIVE: &[&str] = &["brightness", "volume", "mute", "reboot", "screenshot", "restart_app", "exit_kiosk"];

async fn command(a: Admin, State(st): State<Shared>, Json(r): Json<CommandReq>) -> R<Json<Value>> {
    if !COMMANDS.contains(&r.cmd.as_str()) {
        return Err(bad("bilinmeyen komut"));
    }
    let ids: Vec<String> = match r.targets {
        Some(v) => v,
        None => sqlx::query_scalar("SELECT id FROM devices WHERE paired = 1").fetch_all(&st.db).await?,
    };
    // Announcements are state, not one-shot commands: they survive reboots and show in previews.
    let ov = match r.cmd.as_str() {
        "override" => {
            let msg = r.arg.as_ref().and_then(Value::as_str).map(str::trim).unwrap_or("");
            if msg.is_empty() || msg.chars().count() > 280 {
                return Err(bad("duyuru 1–280 karakter olmalı"));
            }
            Some(Some(msg.to_string()))
        }
        "clear_override" => Some(None),
        _ => None,
    };
    if r.cmd == "screenshot" {
        let mut asked = st.hub.shot_asked.lock().unwrap();
        for id in &ids {
            asked.insert(id.clone(), now());
        }
    }
    let mut delivered = 0;
    for id in &ids {
        let msg = match &ov {
            Some(text) => {
                sqlx::query("UPDATE devices SET override_msg = ? WHERE id = ?").bind(text).bind(id).execute(&st.db).await?;
                json!({ "t": "refresh" })
            }
            None => json!({ "t": "cmd", "cmd": r.cmd, "arg": r.arg }),
        };
        let agent = ov.is_none() && NATIVE.contains(&r.cmd.as_str()) && st.hub.agent_send(id, json!({ "cmd": r.cmd, "arg": r.arg }));
        delivered += (st.hub.send(id, &msg) || agent) as usize;
    }
    let target = if ids.len() == 1 { Some(ids[0].as_str()) } else { None };
    // Arguments are short (a percentage, an announcement); keep the log bounded anyway.
    let arg = r.arg.as_ref().map(|v| v.to_string().chars().take(200).collect::<String>());
    a.log(&st, "command.send", target, json!({ "cmd": r.cmd, "arg": arg, "targets": ids.len(), "delivered": delivered })).await;
    st.hub.changed();
    Ok(Json(json!({ "targets": ids.len(), "delivered": delivered })))
}

// ---------- displays ----------

#[derive(Deserialize)]
struct RegisterReq {
    platform: String,
}

async fn device_register(State(st): State<Shared>, ConnectInfo(addr): ConnectInfo<SocketAddr>, Json(r): Json<RegisterReq>) -> R<Json<Value>> {
    let ip = canonical(addr.ip());
    limit(&st, ip, "register", 10, 600).await?;
    // Pending screens heartbeat; ones silent for 15 min after their code expired are abandoned,
    // and none stays pending longer than a day (it re-registers on its own).
    sqlx::query(
        "DELETE FROM devices WHERE paired = 0 AND ((pairing_expires < ?1 AND COALESCE(last_seen, created_at) < ?1) OR created_at < ?2)",
    )
    .bind(now() - 900)
    .bind(now() - 86400)
        .execute(&st.db)
        .await?;
    let pending: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM devices WHERE paired = 0").fetch_one(&st.db).await?;
    if pending >= 200 {
        return Err(ApiError(StatusCode::TOO_MANY_REQUESTS, "çok fazla eşleşmemiş cihaz"));
    }
    let platform = match r.platform.as_str() {
        p @ ("android" | "linux" | "windows") => p,
        _ => "web",
    };
    let id = uuid::Uuid::new_v4().to_string();
    let token = random_token();
    let code = db::unique_pairing_code(&st.db).await?;
    sqlx::query(
        "INSERT INTO devices (id, name, platform, token_hash, pairing_code, pairing_expires, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(format!("Ekran {}", &id[..4].to_uppercase()))
    .bind(platform)
    .bind(sha256(&token))
    .bind(&code)
    .bind(now() + 600)
    .bind(now())
    .execute(&st.db)
    .await?;
    record(&st, "anon", Some(ip), "device.register", Some(&id), json!({ "platform": platform })).await;
    st.hub.changed(); // panels list waiting screens
    Ok(Json(json!({ "device_id": id, "token": token })))
}

async fn display_state_h(d: Device, State(st): State<Shared>) -> R<Json<Value>> {
    display_state(&st, &d.id).await.map(Json)
}

#[derive(sqlx::FromRow)]
struct DevState {
    name: String,
    paired: bool,
    room_id: Option<i64>,
    override_msg: Option<String>,
    pairing_code: Option<String>,
    pairing_expires: Option<i64>,
    platform: String,
}

async fn display_state(st: &Shared, id: &str) -> R<Value> {
    let d: DevState = sqlx::query_as(
        "SELECT name, paired, room_id, override_msg, pairing_code, pairing_expires, platform FROM devices WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&st.db)
    .await?
    .ok_or(NOT_FOUND)?;
    let t = now();

    if !d.paired {
        // Codes live 10 minutes; an idle screen gets a fresh one when it asks.
        let (code, expires) = match (d.pairing_code, d.pairing_expires) {
            (Some(c), Some(e)) if e > t + 5 => (c, e),
            _ => {
                let c = db::unique_pairing_code(&st.db).await?;
                sqlx::query("UPDATE devices SET pairing_code = ?, pairing_expires = ? WHERE id = ?")
                    .bind(&c)
                    .bind(t + 600)
                    .bind(id)
                    .execute(&st.db)
                    .await?;
                (c, t + 600)
            }
        };
        let lang = crate::branding::display_lang(&st.db).await?;
        return Ok(json!({ "paired": false, "pairing": { "code": code, "expires": expires }, "lang": lang, "now": t }));
    }

    let room: Option<Room> = match d.room_id {
        Some(r) => sqlx::query_as(&format!("SELECT {ROOM_COLS} FROM rooms WHERE id = ?")).bind(r).fetch_optional(&st.db).await?,
        None => None,
    };
    // Current and upcoming first, so past meetings can never push them out of the limit.
    let mut events: Vec<Event> = vec![];
    if let Some(r) = &room {
        events = sqlx::query_as(&format!(
            "SELECT {EVENT_COLS} FROM events WHERE room_id = ? AND ends_at > ? AND starts_at < ? ORDER BY starts_at LIMIT 50"
        ))
        .bind(r.id)
        .bind(t)
        .bind(t + 24 * 3600)
        .fetch_all(&st.db)
        .await?;
        let past: Vec<Event> = sqlx::query_as(&format!(
            "SELECT {EVENT_COLS} FROM events WHERE room_id = ? AND ends_at <= ? AND ends_at > ? ORDER BY starts_at DESC LIMIT 30"
        ))
        .bind(r.id)
        .bind(t)
        .bind(t - 12 * 3600)
        .fetch_all(&st.db)
        .await?;
        events.extend(past);
    }
    // Only the extra networks this room's meetings picked: no other network's password reaches the door.
    // ...and only while that meeting still shows the Wi-Fi notice.
    let used: Vec<&str> = events
        .iter()
        .filter(|e| e.notices.as_deref().is_some_and(|n| serde_json::from_str::<Vec<String>>(n).is_ok_and(|l| l.iter().any(|k| k == "wifi"))))
        .filter_map(|e| e.wifi.as_deref())
        .collect();
    let mut wifis = branding::wifi_extra(&st.db).await?;
    if let Some(list) = wifis.as_array_mut() {
        list.retain(|w| w["id"].as_str().is_some_and(|id| used.contains(&id)));
    }
    Ok(json!({
        "paired": true,
        "device": { "id": id, "name": d.name },
        "room": room,
        "events": events,
        "override": d.override_msg,
        "lock": crate::branding::screen_lock(&st.db).await?,
        // Only the Android app checks the PIN offline; every other screen asks the server (rate-limited).
        "kiosk_pin": if d.platform == "android" { branding::kiosk_pin(&st.db).await? } else { Value::Null },
        "branding": branding::payload(st).await?,
        "wifi": branding::wifi(&st.db).await?,
        "wifis": wifis,
        "look": look::for_room(&st.db, room.as_ref().map(|r| r.id)).await?,
        "now": t,
    }))
}

async fn device_room(st: &Shared, id: &str) -> R<i64> {
    let room: Option<i64> = sqlx::query_scalar("SELECT room_id FROM devices WHERE id = ? AND paired = 1")
        .bind(id)
        .fetch_optional(&st.db)
        .await?
        .flatten();
    room.ok_or(bad("ekran bir odaya atanmamış"))
}

#[derive(Deserialize)]
struct BookReq {
    minutes: i64,
    #[serde(default)]
    password: Option<String>,
}

/// Changes made on the door screen itself need the administrator password (unless switched off in Settings).
async fn require_admin_pw(st: &Shared, d: &Device, pw: Option<String>) -> R<()> {
    if !crate::branding::screen_lock(&st.db).await? {
        return Ok(());
    }
    let pw = pw.filter(|p| !p.is_empty()).ok_or(ApiError(StatusCode::FORBIDDEN, "yönetici şifresi gerekli"))?;
    let ip = d.ip.map(canonical).unwrap_or(IpAddr::from([0, 0, 0, 0]));
    limit(st, ip, "screenpw", 10, 300).await?;
    // Any active owner or administrator password unlocks the screen.
    let hashes: Vec<String> = sqlx::query_scalar("SELECT password_hash FROM users WHERE active = 1 AND role IN ('owner', 'admin')").fetch_all(&st.db).await?;
    let mut ok = false;
    for h in hashes {
        if crate::users::verify(h, pw.clone()).await? {
            ok = true;
            break;
        }
    }
    if !ok {
        record(st, &format!("ekran:{}", d.name), d.ip, "device.password_failed", Some(&d.id), Value::Null).await;
        tokio::time::sleep(Duration::from_millis(800)).await;
        return Err(ApiError(StatusCode::FORBIDDEN, "yönetici şifresi yanlış"));
    }
    Ok(())
}

async fn display_book(d: Device, State(st): State<Shared>, Json(r): Json<BookReq>) -> R<Json<Value>> {
    let id = &d.id;
    require_admin_pw(&st, &d, r.password.clone()).await?;
    if ![15, 30, 45, 60, 90, 120].contains(&r.minutes) {
        return Err(bad("geçersiz süre"));
    }
    let room = device_room(&st, id).await?;
    // Not rounded down: a meeting ended early this minute would otherwise overlap.
    let start = now();
    // Stored as text, so written in the door's language; the panel shows it as is.
    let title = if crate::branding::display_lang(&st.db).await? == "en" { "Quick booking" } else { "Hızlı rezervasyon" };
    let eid = insert_event(&st, room, title, None, start, start + r.minutes * 60, (None, None)).await?;
    let detail = json!({ "room": room, "minutes": r.minutes });
    record(&st, &format!("ekran:{}", d.name), d.ip, "event.book", Some(&eid.to_string()), detail).await;
    crate::integrations::emit_booking(&st, "booking.created", eid);
    Ok(Json(json!({ "id": eid })))
}

#[derive(Deserialize)]
struct EndReq {
    event_id: i64,
    #[serde(default)]
    password: Option<String>,
}

async fn display_end(d: Device, State(st): State<Shared>, Json(r): Json<EndReq>) -> R<Json<Value>> {
    let id = &d.id;
    require_admin_pw(&st, &d, r.password.clone()).await?;
    let room = device_room(&st, id).await?;
    let t = now();
    // Only the meeting the door shows, and only while it is running. The room is free from now on;
    // a meeting ended in its first second moves its start back so ends_at > starts_at holds.
    let n = sqlx::query(
        "UPDATE events SET starts_at = MIN(starts_at, ?1 - 1), ends_at = ?1 WHERE id = ?2 AND room_id = ?3 AND starts_at <= ?1 AND ends_at > ?1",
    )
        .bind(t)
        .bind(r.event_id)
        .bind(room)
        .execute(&st.db)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(NOT_FOUND);
    }
    record(&st, &format!("ekran:{}", d.name), d.ip, "event.end_early", Some(&r.event_id.to_string()), json!({ "room": room })).await;
    crate::integrations::emit_booking(&st, "booking.updated", r.event_id);
    notify_room(&st, room).await;
    Ok(Json(json!({ "ok": true })))
}

// ---------- remote management: screenshots, agent, kiosk exit ----------

const SHOT_MAX: usize = 4 << 20;

/// A screen uploads the screenshot it was asked for (JPEG or PNG body).
async fn display_screenshot(d: Device, State(st): State<Shared>, h: HeaderMap, body: axum::body::Bytes) -> R<Json<Value>> {
    let ct = match h.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()) {
        Some("image/jpeg") if body.starts_with(&[0xFF, 0xD8]) => "image/jpeg",
        Some("image/png") if body.starts_with(b"\x89PNG") => "image/png",
        _ => return Err(bad("JPEG ya da PNG olmalı")),
    };
    // Only an answer to the panel's request (within 60 s, once): no unsolicited or repeated uploads.
    let asked = st.hub.shot_asked.lock().unwrap().remove(&d.id);
    if !asked.is_some_and(|t| now() - t <= 60) {
        return Err(ApiError(StatusCode::CONFLICT, "ekran görüntüsü istenmedi"));
    }
    let mut shots = st.hub.shots.lock().unwrap();
    // Screenshots are for a quick look: keep each for 10 minutes at most.
    shots.retain(|_, (at, _, _)| now() - *at < 600);
    shots.insert(d.id.clone(), (now(), ct, body.to_vec()));
    drop(shots);
    st.hub.changed();
    Ok(Json(json!({ "ok": true })))
}

async fn device_screenshot(_: Admin, State(st): State<Shared>, Path(id): Path<String>) -> R<Response> {
    let shot = st.hub.shots.lock().unwrap().get(&id).filter(|(at, _, _)| now() - at < 600).cloned();
    let (at, ct, bytes) = shot.ok_or(NOT_FOUND)?;
    Ok((
        [(header::CONTENT_TYPE, ct.to_string()), (header::CACHE_CONTROL, "no-store".into()), (header::HeaderName::from_static("x-taken-at"), at.to_string())],
        bytes,
    )
        .into_response())
}

/// Long poll for a `roomcrow --screen` agent: commands queued for its screen, or [] after 25 s.
async fn agent_poll(d: Device, State(st): State<Shared>) -> R<Json<Value>> {
    Ok(Json(json!(st.hub.agent_poll(&d.id, Duration::from_secs(25)).await)))
}

#[derive(Deserialize)]
struct KioskExitReq {
    pin: String,
}

/// Browser screens: the hidden corner's "Exit kiosk" checks the kiosk PIN here and tells the agent to close the browser.
async fn display_kiosk_exit(d: Device, State(st): State<Shared>, Json(r): Json<KioskExitReq>) -> R<Json<Value>> {
    // Only a screen run by `roomcrow --screen` can leave kiosk this way; others get no PIN oracle.
    let paired: Option<i64> = sqlx::query_scalar("SELECT paired FROM devices WHERE id = ?").bind(&d.id).fetch_optional(&st.db).await?;
    if paired != Some(1) || !st.hub.agent_online(&d.id) {
        return Ok(Json(json!({ "agent": false })));
    }
    limit(&st, d.ip.unwrap_or(IpAddr::from([0, 0, 0, 0])), "kiosk-pin", 5, 300).await?;
    // Server-wide cap too: many devices or addresses cannot add up to a brute force.
    limit(&st, IpAddr::from([0, 0, 0, 0]), "kiosk-pin-all", 20, 300).await?;
    let p = branding::kiosk_pin(&st.db).await?;
    let ok = sha256(&format!("{}:{}", p["salt"].as_str().unwrap_or(""), r.pin.trim())) == p["hash"].as_str().unwrap_or("-");
    record(&st, &format!("ekran:{}", d.name), d.ip, if ok { "device.kiosk_exit" } else { "security.kiosk_pin_failed" }, Some(&d.id), Value::Null).await;
    if !ok {
        return Err(ApiError(StatusCode::FORBIDDEN, "PIN yanlış"));
    }
    let agent = st.hub.agent_send(&d.id, json!({ "cmd": "exit_kiosk" }));
    Ok(Json(json!({ "agent": agent })))
}

/// The agent swaps its device token for a one-time code (60 s) to put in the browser's URL,
/// so the token itself never shows on a process command line.
async fn agent_handoff(d: Device, State(st): State<Shared>, h: HeaderMap) -> R<Json<Value>> {
    let token = h.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).ok_or(UNAUTHORIZED)?;
    let code = random_token();
    let mut m = st.hub.handoffs.lock().unwrap();
    m.retain(|_, (_, at)| now() - *at < 60);
    if m.len() >= 500 {
        return Err(ApiError(StatusCode::TOO_MANY_REQUESTS, "çok fazla istek"));
    }
    m.insert(code.clone(), (token.to_string(), now()));
    let _ = d.id;
    Ok(Json(json!({ "code": code })))
}

#[derive(Deserialize)]
struct HandoffReq {
    code: String,
}

/// The kiosk page redeems the one-time code for the device token (once, within 60 s).
async fn display_handoff(State(st): State<Shared>, ConnectInfo(addr): ConnectInfo<SocketAddr>, Json(r): Json<HandoffReq>) -> R<Json<Value>> {
    limit(&st, canonical(addr.ip()), "handoff", 30, 600).await?;
    let got = st.hub.handoffs.lock().unwrap().remove(&r.code).filter(|(_, at)| now() - at < 60);
    let (token, _) = got.ok_or(NOT_FOUND)?;
    Ok(Json(json!({ "token": token })))
}
