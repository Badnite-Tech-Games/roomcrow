//! Door-screen appearance (colours, background, widgets, meeting details) and uploaded images.
//! The general look lives in settings; a room may carry its own, which replaces it whole.
use crate::{
    api::{bad, Admin, ApiError, R},
    branding::{get, image_response, image_type, set},
    db::now,
    Shared,
};
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::Response,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::SqlitePool;

/// Leaves room for the request around it under the 1 MB body limit; the panel shrinks photos first.
const ASSET_MAX: usize = 900 * 1024;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Look {
    pub free: String,
    pub soon: String,
    pub busy: String,
    /// "gradient" or "solid".
    pub style: String,
    /// Background image (asset id), tinted with the status colour.
    pub bg: Option<i64>,
    /// Strength of that tint, 20–95 %.
    pub tint: u8,
    pub clock: bool,
    pub date: bool,
    pub weather: bool,
    pub capacity: bool,
    pub timeline: bool,
    pub upcoming: bool,
    /// Footer line such as the guest Wi-Fi; empty hides it.
    pub note: String,
    pub m_title: bool,
    pub m_time: bool,
    pub m_organizer: bool,
    pub m_logo: bool,
    pub m_speakers: bool,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            free: "#178a42".into(),
            soon: "#e07c00".into(),
            busy: "#d02b20".into(),
            style: "gradient".into(),
            bg: None,
            tint: 70,
            clock: true,
            date: true,
            weather: true,
            capacity: true,
            timeline: true,
            upcoming: false,
            note: String::new(),
            m_title: true,
            m_time: true,
            m_organizer: true,
            m_logo: true,
            m_speakers: true,
        }
    }
}

fn hex(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())
}

impl Look {
    /// Colours end up in CSS, so only #rrggbb passes.
    fn check(mut self) -> R<Self> {
        if ![&self.free, &self.soon, &self.busy].iter().all(|c| hex(c)) {
            return Err(bad("renk #rrggbb biçiminde olmalı"));
        }
        if self.style != "gradient" && self.style != "solid" {
            return Err(bad("geçersiz görünüm"));
        }
        self.tint = self.tint.clamp(20, 95);
        self.note = self.note.trim().to_string();
        if self.note.chars().count() > 140 {
            return Err(bad("not en fazla 140 karakter olabilir"));
        }
        Ok(self)
    }
}

fn parse(s: Option<String>) -> Option<Look> {
    s.and_then(|s| serde_json::from_str(&s).ok())
}

pub async fn general(db: &SqlitePool) -> R<Look> {
    Ok(parse(get(db, "look").await?).unwrap_or_default())
}

/// The look a room's screens use: its own, or the general one.
pub async fn for_room(db: &SqlitePool, room: Option<i64>) -> R<Look> {
    if let Some(r) = room {
        let own: Option<Option<String>> = sqlx::query_scalar("SELECT look FROM rooms WHERE id = ?").bind(r).fetch_optional(db).await?;
        if let Some(l) = parse(own.flatten()) {
            return Ok(l);
        }
    }
    general(db).await
}

async fn asset_exists(db: &SqlitePool, id: Option<i64>) -> R<()> {
    if let Some(id) = id {
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM assets WHERE id = ?").bind(id).fetch_one(db).await?;
        if n == 0 {
            return Err(bad("görsel bulunamadı"));
        }
    }
    Ok(())
}

pub async fn general_get(_: Admin, State(st): State<Shared>) -> R<Json<Look>> {
    Ok(Json(general(&st.db).await?))
}

pub async fn general_put(a: Admin, State(st): State<Shared>, Json(l): Json<Look>) -> R<Json<Look>> {
    let l = l.check()?;
    asset_exists(&st.db, l.bg).await?;
    set(&st.db, "look", Some(&serde_json::to_string(&l).unwrap_or_default())).await?;
    a.log(&st, "settings.look", None, json!({ "room": null })).await;
    st.hub.refresh_all();
    Ok(Json(l))
}

pub async fn room_get(_: Admin, State(st): State<Shared>, Path(id): Path<i64>) -> R<Json<Value>> {
    let own: Option<Option<String>> = sqlx::query_scalar("SELECT look FROM rooms WHERE id = ?").bind(id).fetch_optional(&st.db).await?;
    let own = own.ok_or(ApiError(StatusCode::NOT_FOUND, "bulunamadı"))?;
    Ok(Json(json!({ "own": parse(own), "general": general(&st.db).await? })))
}

/// Body: a look, or null to follow the general look again.
pub async fn room_put(a: Admin, State(st): State<Shared>, Path(id): Path<i64>, Json(l): Json<Option<Look>>) -> R<Json<Value>> {
    let l = l.map(Look::check).transpose()?;
    if let Some(l) = &l {
        asset_exists(&st.db, l.bg).await?;
    }
    let text = l.as_ref().map(|l| serde_json::to_string(l).unwrap_or_default());
    let n = sqlx::query("UPDATE rooms SET look = ? WHERE id = ?").bind(text).bind(id).execute(&st.db).await?.rows_affected();
    if n == 0 {
        return Err(ApiError(StatusCode::NOT_FOUND, "bulunamadı"));
    }
    a.log(&st, "settings.look", Some(&id.to_string()), json!({ "room": id, "own": l.is_some() })).await;
    crate::ws::notify_room(&st, id).await;
    room_get(a, State(st), Path(id)).await
}

pub async fn asset_put(a: Admin, State(st): State<Shared>, h: HeaderMap, body: Bytes) -> R<Json<Value>> {
    let mime = image_type(&h)?;
    if body.is_empty() || body.len() > ASSET_MAX {
        return Err(bad("görsel en fazla 900 KB olabilir"));
    }
    // Random ids: the image URL is public, so it must not be guessable by counting.
    // 53 bits keep it exact as a JavaScript number.
    let id: i64 = sqlx::query_scalar("INSERT INTO assets (id, mime, data, created_at) VALUES (?, ?, ?, ?) RETURNING id")
        .bind((rand::random::<u64>() >> 11) as i64)
        .bind(&mime)
        .bind(body.as_ref())
        .bind(now())
        .fetch_one(&st.db)
        .await?;
    a.log(&st, "settings.image", Some(&id.to_string()), json!({ "type": mime, "bytes": body.len() })).await;
    Ok(Json(json!({ "id": id })))
}

/// Public like the company logo: door screens load it as a plain image.
pub async fn asset_get(State(st): State<Shared>, Path(id): Path<i64>) -> R<Response> {
    let row: Option<(String, Vec<u8>)> = sqlx::query_as("SELECT mime, data FROM assets WHERE id = ?").bind(id).fetch_optional(&st.db).await?;
    let (mime, data) = row.ok_or(ApiError(StatusCode::NOT_FOUND, "bulunamadı"))?;
    Ok(image_response(mime, data))
}

/// Drops images nothing points to any more; fresh uploads get a day to be saved.
pub async fn prune_assets(db: &SqlitePool) -> Result<u64, sqlx::Error> {
    Ok(sqlx::query(
        "DELETE FROM assets WHERE created_at < ?1 AND id NOT IN (
            SELECT logo FROM events WHERE logo IS NOT NULL
            UNION SELECT json_extract(look, '$.bg') FROM rooms WHERE json_extract(look, '$.bg') IS NOT NULL
            UNION SELECT json_extract(value, '$.bg') FROM settings WHERE key = 'look' AND json_extract(value, '$.bg') IS NOT NULL)",
    )
    .bind(now() - 86400)
    .execute(db)
    .await?
    .rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_must_be_hex() {
        let ok = Look::default().check().ok().unwrap();
        assert_eq!(ok.tint, 70);
        let bad = Look { busy: "red; background:url(x)".into(), ..Look::default() };
        assert!(bad.check().is_err());
        let partial: Look = serde_json::from_str(r#"{"clock":false}"#).unwrap();
        assert!(!partial.clock && partial.date && partial.free == "#178a42");
    }
}
