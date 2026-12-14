//! Door-screen appearance (colours, background, widgets, meeting details) and uploaded images.
//! The general look lives in settings; a room may carry its own, which replaces it whole.
use crate::{
    api::{bad, Admin, ApiError, R},
    branding::{get, image_type, set},
    db::now,
    Shared,
};
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::SqlitePool;

/// Leaves room for the request around it under the 1 MB body limit; the panel shrinks photos first.
const ASSET_MAX: usize = 900 * 1024;
/// Background videos: only this route lifts the body limit (see api.rs).
pub const VIDEO_MAX: usize = 25 << 20;
const VIDEO_TYPES: &[&str] = &["video/mp4", "video/webm"];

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
    /// Set by the server: the background asset is a video.
    pub bg_video: bool,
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
    /// "classic", "centered", "minimal" or "split".
    pub layout: String,
    /// "s", "m", "l" or "xl".
    pub font_scale: String,
    /// "system", "rounded", "serif", "mono" or "condensed".
    pub font: String,
    pub h24: bool,
    pub seconds: bool,
    pub company: bool,
    pub next: bool,
    pub ring: bool,
    /// How many upcoming meetings the list shows (0–5).
    pub upcoming_n: u8,
    /// "left", "center" or "right".
    pub align: String,
    /// "sharp", "soft" or "round".
    pub radius: String,
    /// Custom status words; empty keeps the default.
    pub lbl_free: String,
    pub lbl_soon: String,
    pub lbl_busy: String,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            free: "#178a42".into(),
            soon: "#e07c00".into(),
            busy: "#d02b20".into(),
            style: "gradient".into(),
            bg: None,
            bg_video: false,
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
            layout: "classic".into(),
            font_scale: "m".into(),
            font: "system".into(),
            h24: true,
            seconds: false,
            company: true,
            next: true,
            ring: true,
            upcoming_n: 3,
            align: "left".into(),
            radius: "soft".into(),
            lbl_free: String::new(),
            lbl_soon: String::new(),
            lbl_busy: String::new(),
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
        let one = |v: &str, ok: &[&str]| ok.contains(&v);
        if !one(&self.layout, &["classic", "centered", "minimal", "split"])
            || !one(&self.font_scale, &["s", "m", "l", "xl"])
            || !one(&self.font, &["system", "rounded", "serif", "mono", "condensed"])
            || !one(&self.align, &["left", "center", "right"])
            || !one(&self.radius, &["sharp", "soft", "round"])
        {
            return Err(bad("geçersiz görünüm"));
        }
        self.upcoming_n = self.upcoming_n.min(5);
        for l in [&mut self.lbl_free, &mut self.lbl_soon, &mut self.lbl_busy] {
            *l = l.trim().to_string();
            if l.chars().count() > 20 || l.chars().any(char::is_control) {
                return Err(bad("durum yazısı en fazla 20 karakter olabilir"));
            }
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

/// Checks the background asset exists and records whether it is a video (never trusted from the client).
async fn check_bg(db: &SqlitePool, l: &mut Look) -> R<()> {
    l.bg_video = false;
    if let Some(id) = l.bg {
        let mime: Option<String> = sqlx::query_scalar("SELECT mime FROM assets WHERE id = ?").bind(id).fetch_optional(db).await?;
        l.bg_video = mime.ok_or_else(|| bad("görsel bulunamadı"))?.starts_with("video/");
    }
    Ok(())
}

pub async fn general_get(_: Admin, State(st): State<Shared>) -> R<Json<Look>> {
    Ok(Json(general(&st.db).await?))
}

pub async fn general_put(a: Admin, State(st): State<Shared>, Json(l): Json<Look>) -> R<Json<Look>> {
    let mut l = l.check()?;
    check_bg(&st.db, &mut l).await?;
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
    let mut l = l.map(Look::check).transpose()?;
    if let Some(l) = &mut l {
        check_bg(&st.db, l).await?;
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
    let ct = h.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).and_then(|v| v.split(';').next()).map(|v| v.trim().to_ascii_lowercase()).unwrap_or_default();
    let mime = if VIDEO_TYPES.contains(&ct.as_str()) {
        // Container signature, so a renamed file cannot sneak in as video.
        let sig = if ct == "video/mp4" { body.get(4..8) == Some(b"ftyp") } else { body.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) };
        if body.is_empty() || body.len() > VIDEO_MAX || !sig {
            return Err(bad("video en fazla 25 MB olabilir (MP4 ya da WebM)"));
        }
        ct
    } else {
        let mime = image_type(&h)?;
        if body.is_empty() || body.len() > ASSET_MAX {
            return Err(bad("görsel en fazla 900 KB olabilir"));
        }
        mime
    };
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

/// One `bytes=` range against a file of `len` bytes: (first, last) inclusive.
fn parse_range(h: &str, len: i64) -> Option<(i64, i64)> {
    let r = h.strip_prefix("bytes=")?;
    if r.contains(',') || len == 0 {
        return None;
    }
    let (a, b) = r.split_once('-')?;
    let (first, last) = match (a.trim(), b.trim()) {
        ("", n) => (len - n.parse::<i64>().ok()?.min(len), len - 1),
        (a, "") => (a.parse().ok()?, len - 1),
        (a, b) => (a.parse().ok()?, b.parse::<i64>().ok()?.min(len - 1)),
    };
    (first >= 0 && first <= last && first < len).then_some((first, last))
}

/// Public like the company logo: door screens load it as a plain image or video (Range for WebView video).
pub async fn asset_get(State(st): State<Shared>, Path(id): Path<i64>, h: HeaderMap) -> R<Response> {
    let row: Option<(String, i64)> = sqlx::query_as("SELECT mime, length(data) FROM assets WHERE id = ?").bind(id).fetch_optional(&st.db).await?;
    let (mime, len) = row.ok_or(ApiError(StatusCode::NOT_FOUND, "bulunamadı"))?;
    let want = h.get(header::RANGE).and_then(|v| v.to_str().ok());
    let range = want.map(|w| parse_range(w, len));
    if let Some(None) = range {
        let mut r = StatusCode::RANGE_NOT_SATISFIABLE.into_response();
        r.headers_mut().insert(header::CONTENT_RANGE, HeaderValue::from_str(&format!("bytes */{len}")).unwrap());
        return Ok(r);
    }
    let (first, last) = range.flatten().unwrap_or((0, len - 1));
    let data: Vec<u8> = if range.is_some() {
        sqlx::query_scalar("SELECT substr(data, ?, ?) FROM assets WHERE id = ?").bind(first + 1).bind(last - first + 1).bind(id).fetch_one(&st.db).await?
    } else {
        sqlx::query_scalar("SELECT data FROM assets WHERE id = ?").bind(id).fetch_one(&st.db).await?
    };
    let mut r = (
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable".into()),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
            // An uploaded SVG opened directly must not run script on this origin.
            (header::CONTENT_SECURITY_POLICY, "default-src 'none'; style-src 'unsafe-inline'; img-src data:; media-src 'self'".into()),
            (header::ACCEPT_RANGES, "bytes".into()),
        ],
        data,
    )
        .into_response();
    if range.is_some() {
        *r.status_mut() = StatusCode::PARTIAL_CONTENT;
        r.headers_mut().insert(header::CONTENT_RANGE, HeaderValue::from_str(&format!("bytes {first}-{last}/{len}")).unwrap());
    }
    Ok(r)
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
    fn ranges() {
        assert_eq!(parse_range("bytes=0-99", 1000), Some((0, 99)));
        assert_eq!(parse_range("bytes=900-", 1000), Some((900, 999)));
        assert_eq!(parse_range("bytes=-100", 1000), Some((900, 999)));
        assert_eq!(parse_range("bytes=0-5000", 1000), Some((0, 999)));
        assert_eq!(parse_range("bytes=1000-", 1000), None);
        assert_eq!(parse_range("bytes=0-1,5-6", 1000), None);
    }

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
