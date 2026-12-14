//! API keys for other systems and the read/write REST API under /api/v1.
use super::{book, clean_email, clean_title, iso, NewEvent};
use crate::{
    api::{bad, Admin, ApiError, R},
    audit::record,
    db::{now, random_token, sha256},
    security::canonical,
    Shared,
};
use axum::{
    extract::{ConnectInfo, FromRequestParts, Path, Query, State},
    http::{header, request::Parts, StatusCode},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::Mutex,
    time::{Duration, Instant},
};

const PER_MINUTE: u32 = 120;
static RATE: Mutex<Option<HashMap<i64, (Instant, u32)>>> = Mutex::new(None);

fn rate_ok(id: i64) -> bool {
    let mut g = RATE.lock().unwrap();
    let m = g.get_or_insert_with(HashMap::new);
    let e = m.entry(id).or_insert((Instant::now(), 0));
    if e.0.elapsed() > Duration::from_secs(60) {
        *e = (Instant::now(), 0);
    }
    e.1 += 1;
    e.1 <= PER_MINUTE
}

pub struct ApiKey {
    id: i64,
    name: String,
    write: bool,
    ip: Option<IpAddr>,
}

impl FromRequestParts<Shared> for ApiKey {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, st: &Shared) -> R<Self> {
        let unauthorized = ApiError(StatusCode::UNAUTHORIZED, "geçersiz API anahtarı");
        let tok = parts.headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).ok_or(unauthorized)?;
        let row: Option<(i64, String, bool, Option<i64>)> = sqlx::query_as("SELECT id, name, write, last_used FROM api_keys WHERE key_hash = ?").bind(sha256(tok.trim())).fetch_optional(&st.db).await?;
        let (id, name, write, last) = row.ok_or(ApiError(StatusCode::UNAUTHORIZED, "geçersiz API anahtarı"))?;
        if !rate_ok(id) {
            return Err(ApiError(StatusCode::TOO_MANY_REQUESTS, "çok fazla istek, biraz bekleyin"));
        }
        // One write a minute at most: reading the API should not hammer the database.
        if last.is_none_or(|l| now() - l >= 60) {
            let _ = sqlx::query("UPDATE api_keys SET last_used = ? WHERE id = ?").bind(now()).bind(id).execute(&st.db).await;
        }
        let ip = parts.extensions.get::<ConnectInfo<SocketAddr>>().map(|c| canonical(c.0.ip()));
        Ok(ApiKey { id, name, write, ip })
    }
}

impl ApiKey {
    fn need_write(&self) -> R<()> {
        if self.write { Ok(()) } else { Err(ApiError(StatusCode::FORBIDDEN, "bu anahtar yalnızca okuyabilir")) }
    }
    async fn log(&self, st: &Shared, action: &str, target: Option<&str>, detail: Value) {
        record(st, &format!("api:{}", self.name), self.ip, action, target, detail).await
    }
}

// ---------- admin ----------

pub async fn list(st: &Shared) -> R<Value> {
    let rows: Vec<(i64, String, String, bool, i64, Option<i64>)> = sqlx::query_as("SELECT id, name, prefix, write, created_at, last_used FROM api_keys ORDER BY id").fetch_all(&st.db).await?;
    Ok(json!(rows.into_iter().map(|(id, name, prefix, write, created_at, last_used)| json!({ "id": id, "name": name, "prefix": prefix, "write": write, "created_at": created_at, "last_used": last_used })).collect::<Vec<_>>()))
}

#[derive(Deserialize)]
pub struct KeyReq {
    name: String,
    #[serde(default)]
    write: bool,
}

/// The key is returned once here and never again; only its SHA-256 is stored.
pub async fn create(a: Admin, State(st): State<Shared>, Json(r): Json<KeyReq>) -> R<Json<Value>> {
    let name: String = r.name.trim().chars().take(60).collect();
    if name.is_empty() {
        return Err(bad("ad 1–80 karakter olmalı"));
    }
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM api_keys").fetch_one(&st.db).await?;
    if n >= 50 {
        return Err(bad("en fazla 50 anahtar"));
    }
    let key = format!("rck_{}", &random_token()[..40]);
    let id: i64 = sqlx::query_scalar("INSERT INTO api_keys (name, key_hash, prefix, write, created_at) VALUES (?, ?, ?, ?, ?) RETURNING id")
        .bind(&name).bind(sha256(&key)).bind(&key[..8]).bind(r.write).bind(now())
        .fetch_one(&st.db)
        .await?;
    a.log(&st, "integration.key_create", Some(&id.to_string()), json!({ "name": name, "write": r.write })).await;
    st.hub.changed();
    Ok(Json(json!({ "id": id, "key": key })))
}

pub async fn revoke(a: Admin, State(st): State<Shared>, Path(id): Path<i64>) -> R<Json<Value>> {
    let n = sqlx::query("DELETE FROM api_keys WHERE id = ?").bind(id).execute(&st.db).await?.rows_affected();
    if n == 0 {
        return Err(ApiError(StatusCode::NOT_FOUND, "bulunamadı"));
    }
    a.log(&st, "integration.key_revoke", Some(&id.to_string()), Value::Null).await;
    st.hub.changed();
    Ok(Json(json!({ "ok": true })))
}

// ---------- /api/v1 ----------

/// Unix seconds, or an RFC 3339 string.
fn when(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.trim().parse::<i64>().ok().or_else(|| chrono::DateTime::parse_from_rfc3339(s.trim()).ok().map(|d| d.timestamp())),
        _ => None,
    }
}

fn ev_json(r: (i64, String, Option<String>, i64, i64, Option<String>)) -> Value {
    json!({ "id": r.0, "title": r.1, "organizer": r.2, "starts_at": r.3, "ends_at": r.4, "start": iso(r.3), "end": iso(r.4), "read_only": r.5.as_deref() == Some("ics") })
}

pub async fn v1_rooms(_: ApiKey, State(st): State<Shared>) -> R<Json<Value>> {
    let rows: Vec<(i64, String, Option<i64>, Option<String>, Option<String>)> =
        sqlx::query_as("SELECT id, name, capacity, floor, email FROM rooms ORDER BY name COLLATE NOCASE").fetch_all(&st.db).await?;
    Ok(Json(json!(rows.into_iter().map(|(id, name, capacity, floor, email)| json!({ "id": id, "name": name, "capacity": capacity, "floor": floor, "email": email })).collect::<Vec<_>>())))
}

#[derive(Deserialize)]
pub struct Range {
    from: Option<String>,
    to: Option<String>,
}

pub async fn v1_events(_: ApiKey, State(st): State<Shared>, Path(room): Path<i64>, Query(q): Query<Range>) -> R<Json<Value>> {
    let from = q.from.as_deref().map(|s| when(&json!(s))).unwrap_or(Some(now())).ok_or(bad("tarih geçersiz"))?;
    let to = q.to.as_deref().map(|s| when(&json!(s))).unwrap_or(Some(from + 7 * 86400)).ok_or(bad("tarih geçersiz"))?;
    if to <= from || to - from > 62 * 86400 {
        return Err(bad("en fazla 62 günlük aralık"));
    }
    let rows: Vec<(i64, String, Option<String>, i64, i64, Option<String>)> = sqlx::query_as(
        "SELECT id, title, organizer, starts_at, ends_at, source FROM events WHERE room_id = ? AND starts_at < ? AND ends_at > ? ORDER BY starts_at LIMIT 1000",
    )
    .bind(room).bind(to).bind(from)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(json!(rows.into_iter().map(ev_json).collect::<Vec<_>>())))
}

#[derive(Deserialize)]
pub struct BookReq {
    title: String,
    organizer: Option<String>,
    organizer_email: Option<String>,
    starts_at: Value,
    ends_at: Value,
}

pub async fn v1_book(k: ApiKey, State(st): State<Shared>, Path(room): Path<i64>, Json(r): Json<BookReq>) -> R<Json<Value>> {
    k.need_write()?;
    let (s, e) = (when(&r.starts_at).ok_or(bad("tarih geçersiz"))?, when(&r.ends_at).ok_or(bad("tarih geçersiz"))?);
    let title = clean_title(&r.title);
    let org = r.organizer.as_deref().map(clean_title);
    let email = r.organizer_email.as_deref().filter(|x| !x.trim().is_empty()).map(clean_email).transpose()?;
    let id = book(&st, &NewEvent { room, title: &title, organizer: org.as_deref(), start: s, end: e, source: None, uid: None, seq: 0, email: email.as_deref() }).await?;
    crate::ws::notify_room(&st, room).await;
    k.log(&st, "event.create", Some(&id.to_string()), json!({ "room": room, "title": title, "starts_at": s, "ends_at": e })).await;
    super::emit_booking(&st, "booking.created", id);
    Ok(Json(json!({ "id": id })))
}

pub async fn v1_cancel(k: ApiKey, State(st): State<Shared>, Path(id): Path<i64>) -> R<Json<Value>> {
    k.need_write()?;
    // Imported calendar entries are read-only here; change them in the source calendar.
    let row: Option<(i64, String, Option<String>, Option<String>)> =
        sqlx::query_as("DELETE FROM events WHERE id = ? AND source IS NOT 'ics' RETURNING room_id, title, organizer, (SELECT name FROM rooms WHERE id = room_id)").bind(id).fetch_optional(&st.db).await?;
    let (room, title, _, room_name) = row.ok_or(ApiError(StatusCode::NOT_FOUND, "bulunamadı"))?;
    crate::ws::notify_room(&st, room).await;
    k.log(&st, "event.delete", Some(&id.to_string()), json!({ "room": room, "title": title })).await;
    super::emit(&st, "booking.cancelled", json!({ "event": { "id": id, "title": title }, "room": { "id": room, "name": room_name } }));
    Ok(Json(json!({ "ok": true })))
}

pub async fn v1_status(_: ApiKey, State(st): State<Shared>) -> R<Json<Value>> {
    let t = now();
    let rooms: Vec<(i64, String)> = sqlx::query_as("SELECT id, name FROM rooms ORDER BY name COLLATE NOCASE").fetch_all(&st.db).await?;
    let evs: Vec<(i64, i64, String, Option<String>, i64, i64)> =
        sqlx::query_as("SELECT id, room_id, title, organizer, starts_at, ends_at FROM events WHERE ends_at > ? AND starts_at < ? ORDER BY starts_at").bind(t).bind(t + 7 * 86400).fetch_all(&st.db).await?;
    let pack = |e: &(i64, i64, String, Option<String>, i64, i64)| json!({ "id": e.0, "title": e.2, "organizer": e.3, "starts_at": e.4, "ends_at": e.5, "start": iso(e.4), "end": iso(e.5) });
    let out: Vec<Value> = rooms
        .iter()
        .map(|(id, name)| {
            let mine: Vec<_> = evs.iter().filter(|e| e.1 == *id).collect();
            let cur = mine.iter().find(|e| e.4 <= t);
            let next = mine.iter().find(|e| e.4 > t);
            // Free until the next meeting starts; a busy room is free again when the running meeting ends.
            json!({ "room_id": id, "name": name, "busy": cur.is_some(), "current": cur.map(|e| pack(e)), "next": next.map(|e| pack(e)),
                    "free_until": if cur.is_some() { Value::Null } else { next.map(|e| json!(e.4)).unwrap_or(Value::Null) } })
        })
        .collect();
    Ok(Json(json!({ "now": t, "rooms": out })))
}
