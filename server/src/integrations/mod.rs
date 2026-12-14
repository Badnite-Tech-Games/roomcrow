//! Integrations: calendar feeds, e-mail booking, webhooks, API keys, CSV.
//! Everything here is admin-only except /api/v1 (API keys). Secrets are stored but never sent back.
mod csv;
mod feeds;
mod hooks;
mod ics;
mod keys;
mod mail;
mod ssrf;

use crate::{
    api::{bad, Admin, ApiError, R},
    Shared,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, post, put},
    Json, Router,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};

pub use hooks::{emit, emit_booking};

pub fn router(st: Shared) -> Router {
    Router::new()
        .route("/api/integrations", get(summary))
        .route("/api/integrations/rooms/{id}", put(room_put))
        .route("/api/integrations/rooms/{id}/sync", post(feeds::sync_now))
        .route("/api/integrations/smtp", put(mail::smtp_put))
        .route("/api/integrations/smtp/test", post(mail::smtp_test))
        .route("/api/integrations/imap", put(mail::imap_put))
        .route("/api/integrations/imap/check", post(mail::imap_check))
        .route("/api/integrations/hooks", post(hooks::create))
        .route("/api/integrations/hooks/{id}", put(hooks::update).delete(hooks::remove))
        .route("/api/integrations/hooks/{id}/test", post(hooks::test))
        .route("/api/integrations/hooks/{id}/log", get(hooks::log))
        .route("/api/integrations/keys", post(keys::create))
        .route("/api/integrations/keys/{id}", delete(keys::revoke))
        .route("/api/integrations/csv/export", get(csv::export))
        .route("/api/integrations/csv/import", post(csv::import))
        .route("/api/v1/rooms", get(keys::v1_rooms))
        .route("/api/v1/rooms/{id}/events", get(keys::v1_events).post(keys::v1_book))
        .route("/api/v1/events/{id}", delete(keys::v1_cancel))
        .route("/api/v1/status", get(keys::v1_status))
        .with_state(st)
}

pub fn spawn(st: Shared) {
    feeds::spawn(st.clone());
    mail::spawn(st.clone());
    hooks::spawn(st);
}

// ---------- shared helpers ----------

pub(crate) async fn cfg_get<T: DeserializeOwned + Default>(st: &Shared, key: &str) -> T {
    let v: Option<String> = sqlx::query_scalar("SELECT value FROM int_config WHERE key = ?").bind(key).fetch_optional(&st.db).await.ok().flatten();
    v.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub(crate) async fn cfg_set<T: Serialize>(st: &Shared, key: &str, v: &T) -> R<()> {
    sqlx::query("INSERT INTO int_config (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value")
        .bind(key)
        .bind(serde_json::to_string(v).unwrap_or_default())
        .execute(&st.db)
        .await?;
    Ok(())
}

/// Only the host of a URL: feed and webhook addresses often carry a secret token.
pub(crate) fn host_of(url: &str) -> String {
    reqwest::Url::parse(url).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default()
}

/// Accepts http(s) (and webcal) URLs only.
pub(crate) fn clean_url(s: &str) -> R<String> {
    let s = s.trim();
    let s = s.strip_prefix("webcal://").map(|r| format!("https://{r}")).unwrap_or_else(|| s.to_string());
    let u = reqwest::Url::parse(&s).map_err(|_| bad("adres geçersiz"))?;
    if !matches!(u.scheme(), "http" | "https") || u.host_str().is_none() || s.len() > 2000 {
        return Err(bad("adres http:// ya da https:// ile başlamalı"));
    }
    Ok(s)
}

pub(crate) fn clean_email(s: &str) -> R<String> {
    let s = s.trim().to_ascii_lowercase();
    let ok = s.len() <= 120 && s.split_once('@').is_some_and(|(a, d)| !a.is_empty() && d.contains('.')) && !s.chars().any(|c| c.is_whitespace() || c.is_control() || "<>\"(),;".contains(c));
    if ok { Ok(s) } else { Err(bad("e-posta adresi geçersiz")) }
}

pub(crate) enum BookErr {
    Conflict,
    Bad,
    Db(sqlx::Error),
}

impl From<BookErr> for ApiError {
    fn from(e: BookErr) -> Self {
        match e {
            BookErr::Conflict => ApiError(StatusCode::CONFLICT, "bu saatte oda dolu"),
            BookErr::Bad => bad("bitiş başlangıçtan sonra ve en fazla 24 saat içinde olmalı"),
            BookErr::Db(e) => e.into(),
        }
    }
}

pub(crate) struct NewEvent<'a> {
    pub room: i64,
    pub title: &'a str,
    pub organizer: Option<&'a str>,
    pub start: i64,
    pub end: i64,
    pub source: Option<&'a str>,
    pub uid: Option<&'a str>,
    pub seq: i64,
    pub email: Option<&'a str>,
}

pub(crate) fn valid_span(start: i64, end: i64) -> bool {
    let ok = |t: i64| (946_684_800..4_102_444_800).contains(&t);
    ok(start) && ok(end) && end > start && end - start <= 24 * 3600
}

/// Insert unless the slot overlaps; one statement so two requests cannot both pass the check.
pub(crate) async fn book(st: &Shared, e: &NewEvent<'_>) -> Result<i64, BookErr> {
    book_in(&st.db, e).await?.ok_or(BookErr::Conflict)
}

pub(crate) async fn book_in<'e, X>(ex: X, e: &NewEvent<'_>) -> Result<Option<i64>, BookErr>
where
    X: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    if !valid_span(e.start, e.end) {
        return Err(BookErr::Bad);
    }
    sqlx::query_scalar(
        "INSERT INTO events (room_id, title, organizer, starts_at, ends_at, source, uid, seq, email)
         SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9
         WHERE EXISTS (SELECT 1 FROM rooms WHERE id = ?1)
           AND NOT EXISTS (SELECT 1 FROM events WHERE room_id = ?1 AND starts_at < ?5 AND ends_at > ?4)
         RETURNING id",
    )
    .bind(e.room)
    .bind(e.title)
    .bind(e.organizer)
    .bind(e.start)
    .bind(e.end)
    .bind(e.source)
    .bind(e.uid)
    .bind(e.seq)
    .bind(e.email)
    .fetch_optional(ex)
    .await
    .map_err(BookErr::Db)
}

pub(crate) fn clean_title(s: &str) -> String {
    let t: String = s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
    if t.is_empty() { "—".into() } else { t }
}

pub(crate) fn iso(t: i64) -> String {
    chrono::DateTime::from_timestamp(t, 0).map(|d| d.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)).unwrap_or_default()
}

// ---------- summary and per-room settings ----------

#[derive(sqlx::FromRow)]
struct RoomRow {
    id: i64,
    name: String,
    email: Option<String>,
    url: Option<String>,
    last_sync: Option<i64>,
    last_count: Option<i64>,
    last_error: Option<String>,
}

async fn summary(_: Admin, State(st): State<Shared>) -> R<Json<Value>> {
    let rooms: Vec<RoomRow> = sqlx::query_as(
        "SELECT r.id, r.name, r.email, f.url, f.last_sync, f.last_count, f.last_error
         FROM rooms r LEFT JOIN ics_feeds f ON f.room_id = r.id ORDER BY r.floor COLLATE NOCASE, r.name COLLATE NOCASE",
    )
    .fetch_all(&st.db)
    .await?;
    let rooms: Vec<Value> = rooms
        .into_iter()
        .map(|r| {
            json!({ "id": r.id, "name": r.name, "email": r.email, "has_feed": r.url.is_some(),
                "feed_host": r.url.as_deref().map(host_of), "last_sync": r.last_sync, "last_count": r.last_count, "last_error": r.last_error })
        })
        .collect();
    Ok(Json(json!({
        "rooms": rooms,
        "smtp": mail::smtp_public(&st).await,
        "imap": mail::imap_public(&st).await,
        "hooks": hooks::list(&st).await?,
        "keys": keys::list(&st).await?,
    })))
}

#[derive(Deserialize)]
struct RoomPut {
    /// Absent = keep, empty = remove.
    email: Option<String>,
    feed_url: Option<String>,
}

async fn room_put(a: Admin, State(st): State<Shared>, Path(id): Path<i64>, Json(r): Json<RoomPut>) -> R<Json<Value>> {
    let exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM rooms WHERE id = ?").bind(id).fetch_one(&st.db).await?;
    if exists == 0 {
        return Err(ApiError(StatusCode::NOT_FOUND, "bulunamadı"));
    }
    if let Some(e) = &r.email {
        let e = if e.trim().is_empty() { None } else { Some(clean_email(e)?) };
        let r2 = sqlx::query("UPDATE rooms SET email = ?1 WHERE id = ?2 AND (?1 IS NULL OR NOT EXISTS (SELECT 1 FROM rooms WHERE lower(email) = ?1 AND id <> ?2))")
            .bind(&e)
            .bind(id)
            .execute(&st.db)
            .await?;
        if r2.rows_affected() == 0 {
            return Err(bad("bu adres başka bir odada kullanılıyor"));
        }
        a.log(&st, "integration.room_email", Some(&id.to_string()), json!({ "set": e.is_some() })).await;
    }
    if let Some(u) = &r.feed_url {
        if u.trim().is_empty() {
            sqlx::query("DELETE FROM ics_feeds WHERE room_id = ?").bind(id).execute(&st.db).await?;
            let n = sqlx::query("DELETE FROM events WHERE room_id = ? AND source = 'ics'").bind(id).execute(&st.db).await?.rows_affected();
            if n > 0 {
                crate::ws::notify_room(&st, id).await;
            }
            a.log(&st, "integration.feed_remove", Some(&id.to_string()), Value::Null).await;
        } else {
            let url = clean_url(u)?;
            sqlx::query("INSERT INTO ics_feeds (room_id, url) VALUES (?1, ?2) ON CONFLICT(room_id) DO UPDATE SET url = ?2, last_error = NULL")
                .bind(id)
                .bind(&url)
                .execute(&st.db)
                .await?;
            a.log(&st, "integration.feed_set", Some(&id.to_string()), json!({ "host": host_of(&url) })).await;
            let st2 = st.clone();
            tokio::spawn(async move { feeds::sync_room(&st2, id).await });
        }
    }
    st.hub.changed();
    Ok(Json(json!({ "ok": true })))
}
