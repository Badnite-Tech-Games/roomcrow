//! Company branding (name, logo) and the weather widget shown in the door screen's top bar.
use crate::{
    api::{bad, Admin, ApiError, R},
    db::now,
    Shared,
};
use axum::{
    body::Bytes,
    extract::State,
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::time::Duration;

const LOGO_TYPES: &[&str] = &["image/png", "image/jpeg", "image/webp", "image/svg+xml"];
const LOGO_MAX: usize = 512 * 1024;
const WEATHER_EVERY: Duration = Duration::from_secs(15 * 60);
/// Older readings are hidden rather than shown as current.
const WEATHER_STALE: i64 = 2 * 3600;

#[derive(Clone, Serialize)]
pub struct Weather {
    temp: i64,
    code: i64,
    day: bool,
    city: String,
    #[serde(skip)]
    at: i64,
}

pub(crate) async fn get(db: &SqlitePool, key: &str) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar("SELECT value FROM settings WHERE key = ?").bind(key).fetch_optional(db).await
}

pub(crate) async fn set(db: &SqlitePool, key: &str, value: Option<&str>) -> Result<(), sqlx::Error> {
    match value {
        Some(v) => sqlx::query("INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value")
            .bind(key)
            .bind(v)
            .execute(db)
            .await
            .map(|_| ()),
        None => sqlx::query("DELETE FROM settings WHERE key = ?").bind(key).execute(db).await.map(|_| ()),
    }
}

async fn logo_version(db: &SqlitePool) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar("SELECT updated_at FROM logo WHERE id = 1").fetch_optional(db).await
}

/// The `branding` block of a display's state.
pub async fn payload(st: &Shared) -> R<Value> {
    let weather = st.weather.lock().unwrap().clone().filter(|w| now() - w.at < WEATHER_STALE);
    Ok(json!({
        "company": get(&st.db, "company").await?,
        "logo": logo_version(&st.db).await?,
        "logo_mono": get(&st.db, "logo_mono").await?.as_deref() != Some("0"),
        "display_lang": display_lang(&st.db).await?,
        "weather": weather,
        "cfg": cfg_public(&st.db).await?,
    }))
}

/// Language of the door screens: "tr" (default) or "en".
/// On unless switched off: changes made on the door screen need the administrator password.
pub async fn screen_lock(db: &sqlx::SqlitePool) -> Result<bool, sqlx::Error> {
    Ok(get(db, "screen_lock").await?.as_deref() != Some("0"))
}

pub async fn display_lang(db: &sqlx::SqlitePool) -> R<&'static str> {
    Ok(if get(db, "display_lang").await?.as_deref() == Some("en") { "en" } else { "tr" })
}

pub async fn settings_get(a: Admin, State(st): State<Shared>) -> R<Json<Value>> {
    let mut v = payload(&st).await?;
    v["city"] = json!(get(&st.db, "city").await?);
    v["screen_lock"] = json!(screen_lock(&st.db).await?);
    // Wi-Fi password, listen address and allowed networks only for roles that may change settings.
    v["cfg"] = if crate::users::allows(&a.role, crate::users::Perm::Settings) { cfg_all(&st.db).await? } else { cfg_public(&st.db).await? };
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct SettingsReq {
    company: Option<String>,
    city: Option<String>,
    #[serde(default)]
    logo_mono: Option<bool>,
    display_lang: Option<String>,
    #[serde(default)]
    screen_lock: Option<bool>,
    /// Everything in `EXTRA`, validated in `put_extra`.
    #[serde(flatten)]
    extra: serde_json::Map<String, Value>,
}

fn clean(s: Option<String>) -> R<Option<String>> {
    match s.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) if s.chars().count() > 80 => Err(bad("en fazla 80 karakter")),
        other => Ok(other.map(String::from)),
    }
}

pub async fn settings_put(a: Admin, State(st): State<Shared>, Json(r): Json<SettingsReq>) -> R<Json<Value>> {
    // Absent company/city keep their value (a null or empty string clears it).
    let company_sent = r.company.is_some();
    let city_sent = r.city.is_some();
    let company = if company_sent { clean(r.company)? } else { get(&st.db, "company").await? };
    let city = if city_sent { clean(r.city)? } else { get(&st.db, "city").await? };
    let display_lang = match r.display_lang.as_deref() {
        None => None,
        Some(l @ ("tr" | "en")) => Some(l),
        Some(_) => return Err(bad("geçersiz dil")),
    };
    // A new door language re-resolves the city too, so its name follows the language.
    let lang_changed = match display_lang {
        Some(l) => l != self::display_lang(&st.db).await?,
        None => false,
    };
    let city_changed = city != get(&st.db, "city").await? || (city.is_some() && lang_changed);
    // Resolve the city before writing anything, so a bad city changes nothing.
    let place = match (&city, city_changed) {
        (Some(c), true) => {
            let lang = match display_lang {
                Some(l) => l,
                None => self::display_lang(&st.db).await?,
            };
            Some(geocode(&st, c, lang).await?)
        }
        _ => None,
    };
    set(&st.db, "company", company.as_deref()).await?;
    if let Some(m) = r.logo_mono {
        set(&st.db, "logo_mono", Some(if m { "1" } else { "0" })).await?;
    }
    if let Some(on) = r.screen_lock {
        set(&st.db, "screen_lock", Some(if on { "1" } else { "0" })).await?;
    }
    if let Some(l) = display_lang {
        set(&st.db, "display_lang", Some(l)).await?;
    }
    if city_changed {
        let (name, lat, lon) = match place {
            Some((n, lat, lon)) => (Some(n), Some(lat.to_string()), Some(lon.to_string())),
            None => (None, None, None),
        };
        set(&st.db, "city", name.as_deref()).await?;
        set(&st.db, "lat", lat.as_deref()).await?;
        set(&st.db, "lon", lon.as_deref()).await?;
        *st.weather.lock().unwrap() = None;
        refresh_weather(&st).await;
    }
    let keys = put_extra(&a, &st, r.extra).await?;
    let detail = json!({ "company": company, "city": city, "logo_mono": r.logo_mono, "display_lang": display_lang, "keys": keys });
    a.log(&st, "settings.update", None, detail).await;
    st.hub.refresh_all();
    settings_get(a, State(st)).await
}

pub async fn logo_get(State(st): State<Shared>) -> R<Response> {
    let row: Option<(String, Vec<u8>)> =
        sqlx::query_as("SELECT mime, data FROM logo WHERE id = 1").fetch_optional(&st.db).await?;
    let (mime, data) = row.ok_or(ApiError(StatusCode::NOT_FOUND, "logo yok"))?;
    Ok(image_response(mime, data))
}

/// Uploaded images are served immutable (ids change on upload) and inert.
pub(crate) fn image_response(mime: String, data: Vec<u8>) -> Response {
    (
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable".into()),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
            // An uploaded SVG opened directly must not run script on this origin.
            (header::CONTENT_SECURITY_POLICY, "default-src 'none'; style-src 'unsafe-inline'; img-src data:".into()),
        ],
        data,
    )
        .into_response()
}

/// The upload's image type, from the allowed list only.
pub(crate) fn image_type(h: &HeaderMap) -> R<String> {
    let mime = h
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .map(|v| v.trim().to_ascii_lowercase())
        .unwrap_or_default();
    if !LOGO_TYPES.contains(&mime.as_str()) {
        return Err(bad("PNG, JPEG, WebP ya da SVG yükleyin"));
    }
    Ok(mime)
}

pub async fn logo_put(a: Admin, State(st): State<Shared>, h: HeaderMap, body: Bytes) -> R<Json<Value>> {
    let mime = image_type(&h)?;
    let mime = mime.as_str();
    if body.is_empty() || body.len() > LOGO_MAX {
        return Err(bad("logo en fazla 512 KB olabilir"));
    }
    // Version doubles as cache-buster; keep it strictly increasing even within one second.
    let version = now().max(logo_version(&st.db).await?.unwrap_or(0) + 1);
    sqlx::query(
        "INSERT INTO logo (id, mime, data, updated_at) VALUES (1, ?, ?, ?)
         ON CONFLICT(id) DO UPDATE SET mime = excluded.mime, data = excluded.data, updated_at = excluded.updated_at",
    )
    .bind(mime)
    .bind(body.as_ref())
    .bind(version)
    .execute(&st.db)
    .await?;
    a.log(&st, "settings.logo_update", None, json!({ "type": mime, "bytes": body.len() })).await;
    st.hub.refresh_all();
    Ok(Json(json!({ "logo": version })))
}

pub async fn logo_delete(a: Admin, State(st): State<Shared>) -> R<Json<Value>> {
    sqlx::query("DELETE FROM logo WHERE id = 1").execute(&st.db).await?;
    a.log(&st, "settings.logo_delete", None, Value::Null).await;
    st.hub.refresh_all();
    Ok(Json(json!({ "ok": true })))
}

// ---------- weather (Open-Meteo: free, no key; the server needs outbound HTTPS) ----------

/// City names come back in the door screens' language.
async fn geocode(st: &Shared, city: &str, lang: &str) -> R<(String, f64, f64)> {
    let unreachable = ApiError(StatusCode::BAD_GATEWAY, "hava durumu servisine ulaşılamadı");
    let v: Value = st
        .http
        .get("https://geocoding-api.open-meteo.com/v1/search")
        .query(&[("name", city), ("count", "1"), ("language", lang), ("format", "json")])
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|_| unreachable)?
        .json()
        .await
        .map_err(|_| ApiError(StatusCode::BAD_GATEWAY, "hava durumu servisine ulaşılamadı"))?;
    let hit = &v["results"][0];
    match (hit["name"].as_str(), hit["latitude"].as_f64(), hit["longitude"].as_f64()) {
        (Some(n), Some(lat), Some(lon)) => Ok((n.to_string(), lat, lon)),
        _ => Err(ApiError(StatusCode::UNPROCESSABLE_ENTITY, "şehir bulunamadı")),
    }
}

pub fn spawn_weather(st: Shared) {
    tokio::spawn(async move {
        loop {
            refresh_weather(&st).await;
            tokio::time::sleep(WEATHER_EVERY).await;
        }
    });
}

async fn refresh_weather(st: &Shared) {
    let (Ok(Some(city)), Ok(Some(lat)), Ok(Some(lon))) =
        (get(&st.db, "city").await, get(&st.db, "lat").await, get(&st.db, "lon").await)
    else {
        return;
    };
    let res = async {
        let v: Value = st
            .http
            .get("https://api.open-meteo.com/v1/forecast")
            .query(&[("latitude", lat.as_str()), ("longitude", lon.as_str()), ("current", "temperature_2m,weather_code,is_day")])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok::<_, reqwest::Error>(v)
    }
    .await;
    let cur = match res {
        Ok(v) => v["current"].clone(),
        Err(e) => return tracing::warn!("hava durumu alınamadı: {e}"),
    };
    let (Some(t), Some(code)) = (cur["temperature_2m"].as_f64(), cur["weather_code"].as_i64()) else {
        return tracing::warn!("hava durumu yanıtı beklenmedik biçimde");
    };
    let w = Weather { temp: t.round() as i64, code, day: cur["is_day"].as_i64() != Some(0), city, at: now() };
    let changed = {
        let mut slot = st.weather.lock().unwrap();
        let changed = slot.as_ref().is_none_or(|o| (o.temp, o.code, o.day, &o.city) != (w.temp, w.code, w.day, &w.city));
        *slot = Some(w);
        changed
    };
    if changed {
        st.hub.refresh_all();
    }
}

// ---------- extra settings (General, Network, Security, Wi-Fi, door defaults, data) ----------

/// Accepted keys of PUT /api/settings besides company, city, logo_mono, display_lang, screen_lock.
const EXTRA: &[&str] = &[
    "tz", "date_fmt", "time_fmt", "week_start", "wifi_ssid", "wifi_password", "wifi_show", "default_notices", "quick_minutes",
    "custom_notices", "custom_ways", "kiosk_pin", "wifi_extra", "work_start", "work_end", "audit_keep_days", "events_keep_days", "session_days", "listen_addr", "allow_nets",
];

async fn text_or(db: &SqlitePool, key: &str, default: &str) -> Result<String, sqlx::Error> {
    Ok(get(db, key).await?.unwrap_or_else(|| default.to_string()))
}

async fn int_or(db: &SqlitePool, key: &str, default: i64) -> Result<i64, sqlx::Error> {
    Ok(get(db, key).await?.and_then(|v| v.parse().ok()).unwrap_or(default))
}

pub async fn session_days(db: &SqlitePool) -> Result<i64, sqlx::Error> {
    int_or(db, "session_days", 30).await
}

pub async fn audit_keep_days(db: &SqlitePool) -> i64 {
    int_or(db, "audit_keep_days", 90).await.unwrap_or(90)
}

pub async fn events_keep_days(db: &SqlitePool) -> i64 {
    int_or(db, "events_keep_days", 0).await.unwrap_or(0)
}

/// PIN that unlocks the kiosk exit on screens (Android settings, browser screens' exit). Default until changed in the panel.
pub const DEFAULT_KIOSK_PIN: &str = "1234";

/// "salt:sha256hex(salt:pin)" for a 4-12 digit PIN; empty input resets to the default.
/// shortcut: a short PIN hash is brute-forceable by anyone holding a paired screen's state; the PIN only guards
/// physical access to the kiosk exit, not data. Use a slow KDF if it ever guards more.
fn kiosk_pin_hash(pin: &str) -> R<String> {
    if pin.is_empty() {
        return Ok(String::new());
    }
    if !(4..=12).contains(&pin.len()) || !pin.bytes().all(|b| b.is_ascii_digit()) {
        return Err(bad("PIN 4-12 rakam olmalı"));
    }
    let salt = hex::encode(rand::random::<[u8; 8]>());
    Ok(format!("{salt}:{}", crate::db::sha256(&format!("{salt}:{pin}"))))
}

/// What screens need to check the kiosk PIN offline: { salt, hash, default }.
pub async fn kiosk_pin(db: &SqlitePool) -> R<Value> {
    let stored = get(db, "kiosk_pin").await?.filter(|s| s.contains(':'));
    let (salt, hash) = match &stored {
        Some(s) => s.split_once(':').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or_default(),
        None => ("default".to_string(), crate::db::sha256(&format!("default:{DEFAULT_KIOSK_PIN}"))),
    };
    Ok(json!({ "salt": salt, "hash": hash, "default": stored.is_none() }))
}

/// Guest Wi-Fi for the door screens; None unless shown on doors and an SSID exists.
pub async fn wifi(db: &SqlitePool) -> R<Value> {
    let ssid = get(db, "wifi_ssid").await?.filter(|s| !s.is_empty());
    Ok(match (ssid, get(db, "wifi_show").await?.as_deref() == Some("1")) {
        (Some(ssid), true) => json!({ "ssid": ssid, "password": get(db, "wifi_password").await?.unwrap_or_default() }),
        _ => Value::Null,
    })
}

/// Extra guest networks a meeting can pick (shown only on that meeting's door).
pub async fn wifi_extra(db: &SqlitePool) -> R<Value> {
    Ok(json_list(get(db, "wifi_extra").await?))
}

fn json_list(v: Option<String>) -> Value {
    v.and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(json!([]))
}

/// Door-relevant defaults; part of the display's branding block.
async fn cfg_public(db: &SqlitePool) -> R<Value> {
    Ok(json!({
        "tz": text_or(db, "tz", "").await?,
        "date_fmt": text_or(db, "date_fmt", "dmy").await?,
        "time_fmt": text_or(db, "time_fmt", "24").await?,
        "week_start": text_or(db, "week_start", "mon").await?,
        "work_start": text_or(db, "work_start", "08:00").await?,
        "work_end": text_or(db, "work_end", "20:00").await?,
        "quick_minutes": int_or(db, "quick_minutes", 30).await?,
        "default_notices": json_list(get(db, "default_notices").await?),
        "custom_notices": json_list(get(db, "custom_notices").await?),
        "custom_ways": json_list(get(db, "custom_ways").await?),
    }))
}

/// Every extra setting with its default, for the Settings page.
async fn cfg_all(db: &SqlitePool) -> R<Value> {
    let mut v = cfg_public(db).await?;
    v["wifi_ssid"] = json!(text_or(db, "wifi_ssid", "").await?);
    v["wifi_password"] = json!(text_or(db, "wifi_password", "").await?);
    v["wifi_show"] = json!(get(db, "wifi_show").await?.as_deref() == Some("1"));
    v["wifi_extra"] = json_list(get(db, "wifi_extra").await?);
    v["audit_keep_days"] = json!(audit_keep_days(db).await);
    v["events_keep_days"] = json!(events_keep_days(db).await);
    v["session_days"] = json!(session_days(db).await?);
    v["listen_addr"] = json!(text_or(db, "listen_addr", "").await?);
    v["allow_nets"] = json_list(get(db, "allow_nets").await?);
    v["kiosk_pin_default"] = json!(get(db, "kiosk_pin").await?.is_none());
    Ok(v)
}

fn one_of(v: &Value, allowed: &[&str]) -> R<String> {
    v.as_str().filter(|s| allowed.contains(s)).map(String::from).ok_or(bad("geçersiz değer"))
}

fn int_in(v: &Value, lo: i64, hi: i64) -> R<String> {
    v.as_i64().filter(|n| (lo..=hi).contains(n)).map(|n| n.to_string()).ok_or(bad("sayı aralık dışında"))
}

fn hhmm(v: &Value) -> R<String> {
    let s = v.as_str().unwrap_or("");
    let ok = s.len() == 5 && s.as_bytes()[2] == b':' && s[..2].parse::<u8>().is_ok_and(|h| h < 24) && s[3..].parse::<u8>().is_ok_and(|m| m < 60);
    if ok { Ok(s.to_string()) } else { Err(bad("saat SS:DD olmalı")) }
}

fn text(v: &Value, max: usize) -> R<String> {
    let s = v.as_str().ok_or(bad("metin olmalı"))?.trim();
    if s.chars().count() > max || s.chars().any(char::is_control) {
        return Err(bad("çok uzun ya da geçersiz karakter"));
    }
    Ok(s.to_string())
}

/// Validates and stores the extra keys; returns the changed key names. Empty text resets a key to its default.
async fn put_extra(a: &Admin, st: &Shared, m: serde_json::Map<String, Value>) -> R<Vec<String>> {
    let mut out: Vec<(String, Option<String>)> = vec![];
    for (k, v) in &m {
        if !EXTRA.contains(&k.as_str()) {
            return Err(bad("bilinmeyen ayar"));
        }
        let val = match k.as_str() {
            "tz" => {
                let s = text(v, 40)?;
                if !s.is_empty() && s.parse::<chrono_tz::Tz>().is_err() {
                    return Err(bad("geçersiz saat dilimi"));
                }
                s
            }
            "date_fmt" => one_of(v, &["dmy", "mdy", "ymd"])?,
            "time_fmt" => one_of(v, &["24", "12"])?,
            "week_start" => one_of(v, &["mon", "sun", "sat"])?,
            "wifi_ssid" => text(v, 32)?,
            "wifi_password" => text(v, 63)?,
            "wifi_show" => if v.as_bool().ok_or(bad("açık/kapalı olmalı"))? { "1" } else { "0" }.to_string(),
            "default_notices" => {
                let list: Vec<String> = serde_json::from_value(v.clone()).map_err(|_| bad("geçersiz duyuru"))?;
                crate::presets::notices(&list)?.unwrap_or_default()
            }
            "custom_notices" | "custom_ways" => {
                let list: Vec<crate::presets::CustomDef> = serde_json::from_value(v.clone()).map_err(|_| bad("geçersiz özel kayıt"))?;
                crate::presets::custom_defs(&list, k == "custom_notices")?.unwrap_or_default()
            }
            "wifi_extra" => {
                let list: Vec<crate::presets::WifiNet> = serde_json::from_value(v.clone()).map_err(|_| bad("geçersiz Wi-Fi ağı"))?;
                crate::presets::wifi_nets(&list)?.unwrap_or_default()
            }
            "kiosk_pin" => kiosk_pin_hash(&text(v, 12)?)?,
            "quick_minutes" => {
                let n = int_in(v, 15, 120)?;
                one_of(&json!(n), &["15", "30", "45", "60", "90", "120"])?
            }
            "work_start" | "work_end" => hhmm(v)?,
            "audit_keep_days" => int_in(v, 7, 3650)?,
            "events_keep_days" => if v.as_i64() == Some(0) { "0".into() } else { int_in(v, 30, 3650)? },
            "session_days" => int_in(v, 1, 90)?,
            "listen_addr" => crate::system::validate_bind(&text(v, 45)?)?.unwrap_or_default(),
            "allow_nets" => {
                let list: Vec<String> = serde_json::from_value(v.clone()).map_err(|_| bad("geçersiz ağ"))?;
                crate::system::validate_allow(&list, a.ip)?
            }
            _ => unreachable!(),
        };
        out.push((k.clone(), Some(val).filter(|s| !s.is_empty())));
    }
    let pick = |key: &str| out.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
    let start = match pick("work_start") { Some(v) => v, None => get(&st.db, "work_start").await? };
    let end = match pick("work_end") { Some(v) => v, None => get(&st.db, "work_end").await? };
    if start.as_deref().unwrap_or("08:00") >= end.as_deref().unwrap_or("20:00") {
        return Err(bad("mesai bitişi başlangıçtan sonra olmalı"));
    }
    for (k, v) in &out {
        set(&st.db, k, v.as_deref()).await?;
    }
    Ok(out.into_iter().map(|(k, _)| k).collect())
}
