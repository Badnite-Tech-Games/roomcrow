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
    }))
}

/// Language of the door screens: "tr" (default) or "en".
pub async fn display_lang(db: &sqlx::SqlitePool) -> R<&'static str> {
    Ok(if get(db, "display_lang").await?.as_deref() == Some("en") { "en" } else { "tr" })
}

pub async fn settings_get(_: Admin, State(st): State<Shared>) -> R<Json<Value>> {
    let mut v = payload(&st).await?;
    v["city"] = json!(get(&st.db, "city").await?);
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct SettingsReq {
    company: Option<String>,
    city: Option<String>,
    logo_mono: bool,
    display_lang: Option<String>,
}

fn clean(s: Option<String>) -> R<Option<String>> {
    match s.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) if s.chars().count() > 80 => Err(bad("en fazla 80 karakter")),
        other => Ok(other.map(String::from)),
    }
}

pub async fn settings_put(a: Admin, State(st): State<Shared>, Json(r): Json<SettingsReq>) -> R<Json<Value>> {
    let company = clean(r.company)?;
    let city = clean(r.city)?;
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
    set(&st.db, "logo_mono", Some(if r.logo_mono { "1" } else { "0" })).await?;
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
    let detail = json!({ "company": company, "city": city, "logo_mono": r.logo_mono, "display_lang": display_lang });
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
