//! Outgoing webhooks: generic JSON (HMAC signed), Slack and Microsoft Teams.
use super::{clean_url, host_of, iso};
use crate::{
    api::{bad, Admin, ApiError, R},
    db::now,
    Shared,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use hmac::{Hmac, Mac};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::Sha256;
use std::{
    collections::{HashMap, HashSet},
    sync::Mutex,
    time::Duration,
};

pub const KINDS: &[&str] = &[
    "booking.created", "booking.updated", "booking.cancelled", "meeting.started", "meeting.ended",
    "room.busy", "room.free", "screen.online", "screen.offline",
];
const BACKOFF: [u64; 3] = [1, 5, 25];

/// `sha256=<hex>` over the exact request body.
pub fn sign(secret: &str, body: &[u8]) -> String {
    let mut m = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("any key length");
    m.update(body);
    format!("sha256={}", hex::encode(m.finalize().into_bytes()))
}

#[derive(sqlx::FromRow, Clone)]
struct Hook {
    id: i64,
    name: String,
    url: String,
    kind: String,
    secret: Option<String>,
    events: String,
    enabled: bool,
}

fn human(kind: &str, d: &Value) -> String {
    let room = d["room"]["name"].as_str().unwrap_or("?");
    let title = d["event"]["title"].as_str().unwrap_or("");
    let when = match (d["event"]["starts_at"].as_i64(), d["event"]["ends_at"].as_i64()) {
        (Some(s), Some(e)) => format!(" ({} - {} UTC)", iso(s).get(11..16).unwrap_or(""), iso(e).get(11..16).unwrap_or("")),
        _ => String::new(),
    };
    match kind {
        "booking.created" => format!("Room booked: {room} - {title}{when}"),
        "booking.updated" => format!("Booking changed: {room} - {title}{when}"),
        "booking.cancelled" => format!("Booking cancelled: {room} - {title}"),
        "meeting.started" => format!("Meeting started: {room} - {title}"),
        "meeting.ended" => format!("Meeting ended: {room} - {title}"),
        "room.busy" => format!("{room} is now busy"),
        "room.free" => format!("{room} is now free"),
        "screen.online" => format!("Screen online: {}", d["screen"]["name"].as_str().unwrap_or("?")),
        "screen.offline" => format!("Screen offline: {}", d["screen"]["name"].as_str().unwrap_or("?")),
        _ => d["message"].as_str().unwrap_or("Roomcrow test message").to_string(),
    }
}

fn body_for(h: &Hook, kind: &str, data: &Value) -> Vec<u8> {
    let text = human(kind, data);
    let v = match h.kind.as_str() {
        "slack" => json!({ "text": text }),
        "teams" => json!({ "@type": "MessageCard", "@context": "http://schema.org/extensions", "summary": text, "title": "Roomcrow", "text": text }),
        _ => json!({ "event": kind, "timestamp": iso(now()), "data": data }),
    };
    v.to_string().into_bytes()
}

/// One delivery with retries; the outcome goes to the log (last 50 per endpoint).
async fn deliver(st: &Shared, h: &Hook, kind: &str, data: &Value, retries: bool) -> (bool, Option<u16>, Option<String>) {
    let body = body_for(h, kind, data);
    let delivery = crate::db::random_token()[..16].to_string();
    let (mut ok, mut status, mut err, mut attempts) = (false, None, None, 0);
    for i in 0..=(if retries { BACKOFF.len() } else { 0 }) {
        if i > 0 {
            tokio::time::sleep(Duration::from_secs(BACKOFF[i - 1])).await;
        }
        attempts += 1;
        let (client, url) = match super::ssrf::client(st, &h.url, Duration::from_secs(10)).await {
            Ok(x) => x,
            Err(e) => {
                err = Some(e.to_string());
                break;
            }
        };
        let mut req = client
            .post(url)
            .header("Content-Type", "application/json")
            .header("X-Roomcrow-Event", kind)
            .header("X-Roomcrow-Delivery", &delivery)
            .body(body.clone());
        if let Some(s) = h.secret.as_deref().filter(|s| !s.is_empty()) {
            req = req.header("X-Roomcrow-Signature", sign(s, &body));
        }
        match req.send().await {
            Ok(r) => {
                status = Some(r.status().as_u16());
                ok = r.status().is_success();
                err = (!ok).then(|| format!("HTTP {}", r.status().as_u16()));
            }
            Err(e) => {
                status = None;
                err = Some(if e.is_timeout() { "timeout".to_string() } else { "connection failed".to_string() });
            }
        }
        if ok {
            break;
        }
    }
    let _ = sqlx::query("INSERT INTO webhook_log (ts, hook_id, event, ok, status, attempts, error) VALUES (?, ?, ?, ?, ?, ?, ?)")
        .bind(now())
        .bind(h.id)
        .bind(kind)
        .bind(ok)
        .bind(status.map(i64::from))
        .bind(attempts)
        .bind(&err)
        .execute(&st.db)
        .await;
    let _ = sqlx::query("DELETE FROM webhook_log WHERE hook_id = ?1 AND id NOT IN (SELECT id FROM webhook_log WHERE hook_id = ?1 ORDER BY id DESC LIMIT 50)")
        .bind(h.id)
        .execute(&st.db)
        .await;
    (ok, status, err)
}

/// Fire-and-forget: never slows down or fails the action that caused it.
pub fn emit(st: &Shared, kind: &'static str, data: Value) {
    let st = st.clone();
    tokio::spawn(async move {
        let hooks: Vec<Hook> = sqlx::query_as("SELECT id, name, url, kind, secret, events, enabled FROM webhooks WHERE enabled = 1").fetch_all(&st.db).await.unwrap_or_default();
        for h in hooks.into_iter().filter(|h| h.events.split(',').any(|e| e == kind)) {
            let (st, data) = (st.clone(), data.clone());
            tokio::spawn(async move {
                deliver(&st, &h, kind, &data, true).await;
            });
        }
    });
}

#[derive(sqlx::FromRow)]
struct EvRow {
    id: i64,
    room_id: i64,
    title: String,
    organizer: Option<String>,
    starts_at: i64,
    ends_at: i64,
    source: Option<String>,
    email: Option<String>,
    room: String,
}

const EV_SQL: &str = "SELECT e.id, e.room_id, e.title, e.organizer, e.starts_at, e.ends_at, e.source, e.email, r.name AS room FROM events e JOIN rooms r ON r.id = e.room_id";

fn ev_data(e: &EvRow) -> Value {
    json!({
        "event": { "id": e.id, "title": e.title, "organizer": e.organizer, "starts_at": e.starts_at, "ends_at": e.ends_at,
                   "start": iso(e.starts_at), "end": iso(e.ends_at) },
        "room": { "id": e.room_id, "name": e.room },
    })
}

/// booking.created / booking.updated by event id (after the write succeeded).
pub fn emit_booking(st: &Shared, kind: &'static str, event_id: i64) {
    let st = st.clone();
    tokio::spawn(async move {
        let Ok(Some(e)) = sqlx::query_as::<_, EvRow>(&format!("{EV_SQL} WHERE e.id = ?")).bind(event_id).fetch_optional(&st.db).await else { return };
        emit(&st, kind, ev_data(&e));
        // Confirmation to an organizer whose address is known (e.g. given through the API).
        if kind == "booking.created" && e.source.is_none() {
            if let Some(to) = &e.email {
                super::mail::confirm(&st, to, &e.room, &e.title, e.starts_at, e.ends_at).await;
            }
        }
    });
}

// ---------- ticker: meeting.* room.* screen.* ----------

#[derive(Default)]
struct Tick {
    inited: bool,
    running: HashMap<i64, Value>,
    busy: HashMap<i64, bool>,
    screens: HashMap<String, (bool, u8)>,
}
static TICK: Mutex<Option<Tick>> = Mutex::new(None);

pub fn spawn(st: Shared) {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(30)).await;
            tick(&st).await;
        }
    });
}

async fn tick(st: &Shared) {
    let t = now();
    let Ok(rows) = sqlx::query_as::<_, EvRow>(&format!("{EV_SQL} WHERE e.starts_at <= ?1 AND e.ends_at > ?1")).bind(t).fetch_all(&st.db).await else { return };
    let rooms: Vec<(i64, String)> = sqlx::query_as("SELECT id, name FROM rooms").fetch_all(&st.db).await.unwrap_or_default();
    let devs: Vec<(String, String, Option<i64>)> = sqlx::query_as("SELECT id, name, room_id FROM devices WHERE paired = 1").fetch_all(&st.db).await.unwrap_or_default();
    let mut out: Vec<(&'static str, Value)> = vec![];
    {
        let mut g = TICK.lock().unwrap();
        let s = g.get_or_insert_with(Tick::default);
        let quiet = !s.inited;
        s.inited = true;
        let cur: HashMap<i64, &EvRow> = rows.iter().map(|e| (e.id, e)).collect();
        for e in rows.iter().filter(|e| !s.running.contains_key(&e.id)) {
            if !quiet {
                out.push(("meeting.started", ev_data(e)));
            }
        }
        let gone: Vec<i64> = s.running.keys().filter(|k| !cur.contains_key(k)).copied().collect();
        for k in gone {
            if let Some(d) = s.running.remove(&k) {
                out.push(("meeting.ended", d));
            }
        }
        for e in &rows {
            s.running.insert(e.id, ev_data(e));
        }
        let busy_now: HashSet<i64> = rows.iter().map(|e| e.room_id).collect();
        for (id, name) in &rooms {
            let b = busy_now.contains(id);
            if let Some(prev) = s.busy.insert(*id, b) {
                if prev != b {
                    out.push((if b { "room.busy" } else { "room.free" }, json!({ "room": { "id": id, "name": name } })));
                }
            }
        }
        for (id, name, room) in &devs {
            let on = st.hub.online(id);
            let e = s.screens.entry(id.clone()).or_insert((on, 0));
            let data = json!({ "screen": { "id": id, "name": name }, "room": room.and_then(|r| rooms.iter().find(|x| x.0 == r)).map(|(i, n)| json!({ "id": i, "name": n })) });
            if on {
                e.1 = 0;
                if !e.0 {
                    e.0 = true;
                    out.push(("screen.online", data));
                }
            } else if e.0 {
                // Two quiet ticks (about a minute) so a reconnect does not page anyone.
                e.1 += 1;
                if e.1 >= 2 {
                    e.0 = false;
                    e.1 = 0;
                    out.push(("screen.offline", data));
                }
            }
        }
    }
    for (k, d) in out {
        emit(st, k, d);
    }
}

// ---------- admin endpoints ----------

pub async fn list(st: &Shared) -> R<Value> {
    let hooks: Vec<Hook> = sqlx::query_as("SELECT id, name, url, kind, secret, events, enabled FROM webhooks ORDER BY id").fetch_all(&st.db).await?;
    let mut out = vec![];
    for h in hooks {
        let last: Option<(i64, bool, Option<i64>)> = sqlx::query_as("SELECT ts, ok, status FROM webhook_log WHERE hook_id = ? ORDER BY id DESC LIMIT 1").bind(h.id).fetch_optional(&st.db).await?;
        out.push(json!({
            "id": h.id, "name": h.name, "kind": h.kind, "host": host_of(&h.url), "has_secret": h.secret.as_deref().is_some_and(|s| !s.is_empty()),
            "events": h.events.split(',').filter(|e| !e.is_empty()).collect::<Vec<_>>(), "enabled": h.enabled,
            "last": last.map(|(ts, ok, status)| json!({ "ts": ts, "ok": ok, "status": status })),
        }));
    }
    Ok(json!(out))
}

#[derive(Deserialize)]
pub struct HookReq {
    name: String,
    /// Absent or empty on update = keep.
    url: Option<String>,
    kind: String,
    /// Absent = keep, empty = remove.
    secret: Option<String>,
    events: Vec<String>,
    #[serde(default = "yes")]
    enabled: bool,
}
fn yes() -> bool {
    true
}

fn validate(r: &HookReq) -> R<(String, String)> {
    let name: String = r.name.trim().chars().take(60).collect();
    if name.is_empty() {
        return Err(bad("ad 1–80 karakter olmalı"));
    }
    if !["generic", "slack", "teams"].contains(&r.kind.as_str()) {
        return Err(bad("geçersiz tür"));
    }
    let ev: Vec<&str> = r.events.iter().map(String::as_str).filter(|e| KINDS.contains(e)).collect();
    Ok((name, ev.join(",")))
}

pub async fn create(a: Admin, State(st): State<Shared>, Json(r): Json<HookReq>) -> R<Json<Value>> {
    let (name, events) = validate(&r)?;
    let url = clean_url(r.url.as_deref().unwrap_or(""))?;
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM webhooks").fetch_one(&st.db).await?;
    if n >= 20 {
        return Err(bad("en fazla 20 uç nokta"));
    }
    let secret = r.secret.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(|s| s.chars().take(200).collect::<String>());
    let id: i64 = sqlx::query_scalar("INSERT INTO webhooks (name, url, kind, secret, events, enabled, created_at) VALUES (?, ?, ?, ?, ?, ?, ?) RETURNING id")
        .bind(&name).bind(&url).bind(&r.kind).bind(secret).bind(&events).bind(r.enabled).bind(now())
        .fetch_one(&st.db)
        .await?;
    a.log(&st, "integration.hook_create", Some(&id.to_string()), json!({ "name": name, "kind": r.kind, "host": host_of(&url) })).await;
    st.hub.changed();
    Ok(Json(json!({ "id": id })))
}

pub async fn update(a: Admin, State(st): State<Shared>, Path(id): Path<i64>, Json(r): Json<HookReq>) -> R<Json<Value>> {
    let (name, events) = validate(&r)?;
    let url = match r.url.as_deref().map(str::trim).filter(|u| !u.is_empty()) {
        Some(u) => Some(clean_url(u)?),
        None => None,
    };
    let (set_secret, secret) = match &r.secret {
        None => (false, None),
        Some(s) => (true, Some(s.trim().chars().take(200).collect::<String>()).filter(|s| !s.is_empty())),
    };
    let n = sqlx::query(
        "UPDATE webhooks SET name = ?1, url = COALESCE(?2, url), kind = ?3, secret = CASE WHEN ?4 THEN ?5 ELSE secret END, events = ?6, enabled = ?7 WHERE id = ?8",
    )
    .bind(&name).bind(&url).bind(&r.kind).bind(set_secret).bind(secret).bind(&events).bind(r.enabled).bind(id)
    .execute(&st.db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(ApiError(StatusCode::NOT_FOUND, "bulunamadı"));
    }
    a.log(&st, "integration.hook_update", Some(&id.to_string()), json!({ "name": name, "enabled": r.enabled })).await;
    st.hub.changed();
    Ok(Json(json!({ "ok": true })))
}

pub async fn remove(a: Admin, State(st): State<Shared>, Path(id): Path<i64>) -> R<Json<Value>> {
    let n = sqlx::query("DELETE FROM webhooks WHERE id = ?").bind(id).execute(&st.db).await?.rows_affected();
    if n == 0 {
        return Err(ApiError(StatusCode::NOT_FOUND, "bulunamadı"));
    }
    a.log(&st, "integration.hook_delete", Some(&id.to_string()), Value::Null).await;
    st.hub.changed();
    Ok(Json(json!({ "ok": true })))
}

pub async fn test(a: Admin, State(st): State<Shared>, Path(id): Path<i64>) -> R<Json<Value>> {
    let h: Hook = sqlx::query_as("SELECT id, name, url, kind, secret, events, enabled FROM webhooks WHERE id = ?")
        .bind(id)
        .fetch_optional(&st.db)
        .await?
        .ok_or(ApiError(StatusCode::NOT_FOUND, "bulunamadı"))?;
    let (ok, status, error) = deliver(&st, &h, "test", &json!({ "message": "Roomcrow test message" }), false).await;
    a.log(&st, "integration.hook_test", Some(&id.to_string()), json!({ "ok": ok })).await;
    st.hub.changed();
    Ok(Json(json!({ "ok": ok, "status": status, "error": error })))
}

pub async fn log(_: Admin, State(st): State<Shared>, Path(id): Path<i64>) -> R<Json<Value>> {
    let rows: Vec<(i64, String, bool, Option<i64>, i64, Option<String>)> =
        sqlx::query_as("SELECT ts, event, ok, status, attempts, error FROM webhook_log WHERE hook_id = ? ORDER BY id DESC LIMIT 50").bind(id).fetch_all(&st.db).await?;
    Ok(Json(rows.into_iter().map(|(ts, event, ok, status, attempts, error)| json!({ "ts": ts, "event": event, "ok": ok, "status": status, "attempts": attempts, "error": error })).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_matches_rfc4231_case2() {
        // HMAC-SHA256, key "Jefe", data "what do ya want for nothing?"
        assert_eq!(sign("Jefe", b"what do ya want for nothing?"), "sha256=5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
    }

    #[test]
    fn slack_and_generic_bodies() {
        let h = Hook { id: 1, name: "n".into(), url: "http://x".into(), kind: "slack".into(), secret: None, events: String::new(), enabled: true };
        let d = json!({ "room": { "id": 1, "name": "Oda A" }, "event": { "title": "Plan" } });
        let b: Value = serde_json::from_slice(&body_for(&h, "meeting.started", &d)).unwrap();
        assert_eq!(b["text"], "Meeting started: Oda A - Plan");
        let g = Hook { kind: "generic".into(), ..h };
        let b: Value = serde_json::from_slice(&body_for(&g, "room.free", &d)).unwrap();
        assert_eq!(b["event"], "room.free");
        assert_eq!(b["data"]["room"]["name"], "Oda A");
    }
}
