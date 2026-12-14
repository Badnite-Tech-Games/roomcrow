//! ICS feeds: one URL per room, polled every 5 minutes. Imported meetings are replaced on each sync.
use super::{clean_title, ics};
use crate::{api::{Admin, ApiError, R}, db::now, Shared};
use axum::{extract::{Path, State}, http::StatusCode, Json};
use serde_json::{json, Value};
use std::time::Duration;

const MAX_BYTES: usize = 5 << 20;
const WINDOW_DAYS: i64 = 60;

pub fn spawn(st: Shared) {
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(15)).await;
        loop {
            let ids: Vec<i64> = sqlx::query_scalar("SELECT room_id FROM ics_feeds").fetch_all(&st.db).await.unwrap_or_default();
            for id in ids {
                let _ = sync_room(&st, id).await;
            }
            tokio::time::sleep(Duration::from_secs(300)).await;
        }
    });
}

pub async fn sync_now(a: Admin, State(st): State<Shared>, Path(id): Path<i64>) -> R<Json<Value>> {
    let has: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ics_feeds WHERE room_id = ?").bind(id).fetch_one(&st.db).await?;
    if has == 0 {
        return Err(ApiError(StatusCode::NOT_FOUND, "bulunamadı"));
    }
    let r = sync_room(&st, id).await;
    a.log(&st, "integration.feed_sync", Some(&id.to_string()), json!({ "ok": r.is_ok() })).await;
    st.hub.changed();
    Ok(Json(json!({ "ok": r.is_ok(), "count": r.as_ref().ok(), "error": r.err() })))
}

/// Short, generic, URL-free messages (feed URLs carry secrets; upstream text is never passed on).
/// They are Turkish source strings the panel translates.
async fn fetch(st: &Shared, url: &str) -> Result<String, &'static str> {
    // Redirects are followed by hand so every hop is vetted again (no jumping to an internal address).
    let mut url = url.to_string();
    let mut hops = 0;
    let mut resp = loop {
        let (c, u) = super::ssrf::client(st, &url, Duration::from_secs(15)).await?;
        let r = c.get(u.clone()).header("Accept", "text/calendar, */*").send().await.map_err(|e| {
            if e.is_timeout() { "zaman aşımı" } else { "bağlanılamadı" }
        })?;
        if r.status().is_redirection() && hops < 3 {
            let loc = r.headers().get("location").and_then(|v| v.to_str().ok()).ok_or("sunucu hata verdi")?;
            url = u.join(loc).map_err(|_| "sunucu hata verdi")?.to_string();
            hops += 1;
            continue;
        }
        break r;
    };
    if !resp.status().is_success() {
        return Err(match resp.status().as_u16() {
            401 | 403 => "erişim reddedildi (HTTP 401/403)",
            404 => "adres bulunamadı (HTTP 404)",
            _ => "sunucu hata verdi",
        });
    }
    let mut buf: Vec<u8> = vec![];
    while let Some(c) = resp.chunk().await.map_err(|_| "bağlantı kesildi")? {
        buf.extend_from_slice(&c);
        if buf.len() > MAX_BYTES {
            return Err("dosya çok büyük (en fazla 5 MB)");
        }
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

/// Returns the number of imported meetings. The outcome is stored for the panel either way.
pub async fn sync_room(st: &Shared, room: i64) -> Result<i64, &'static str> {
    let url: Option<String> = sqlx::query_scalar("SELECT url FROM ics_feeds WHERE room_id = ?").bind(room).fetch_optional(&st.db).await.ok().flatten();
    let Some(url) = url else { return Err("kaynak yok") };
    let res = run(st, room, &url).await;
    let _ = sqlx::query("UPDATE ics_feeds SET last_sync = ?, last_count = COALESCE(?, last_count), last_error = ? WHERE room_id = ?")
        .bind(now())
        .bind(res.as_ref().ok())
        .bind(res.as_ref().err())
        .bind(room)
        .execute(&st.db)
        .await;
    st.hub.changed();
    res
}

async fn run(st: &Shared, room: i64, url: &str) -> Result<i64, &'static str> {
    let text = fetch(st, url).await?;
    if !text.contains("BEGIN:VCALENDAR") {
        return Err("bu bir takvim dosyası değil");
    }
    let t = now();
    let cal = ics::parse(&text);
    let occ = ics::expand(&cal, t - 86400, t + WINDOW_DAYS * 86400);
    let db = |_| "veritabanı hatası";
    let mut tx = st.db.begin().await.map_err(db)?;
    let mut old: Vec<(String, i64, i64)> =
        sqlx::query_as("SELECT COALESCE(uid, ''), starts_at, ends_at FROM events WHERE room_id = ? AND source = 'ics'").bind(room).fetch_all(&mut *tx).await.map_err(db)?;
    sqlx::query("DELETE FROM events WHERE room_id = ? AND source = 'ics'").bind(room).execute(&mut *tx).await.map_err(db)?;
    let mut n = 0i64;
    for o in occ.iter().take(2000) {
        // Imported meetings never block the sync: no overlap check, only a sane time range.
        // All-day entries may span several days; the other writers cap at 24 h, imports do not.
        let (s, e) = (o.start, o.end);
        if !(946_684_800..4_102_444_800).contains(&s) || e <= s || e - s > 366 * 86400 {
            continue;
        }
        let r = sqlx::query("INSERT INTO events (room_id, title, organizer, starts_at, ends_at, source, uid) VALUES (?, ?, ?, ?, ?, 'ics', ?)")
            .bind(room)
            .bind(clean_title(&o.title))
            .bind(o.organizer.as_deref().map(clean_title))
            .bind(s)
            .bind(e)
            .bind(&o.uid)
            .execute(&mut *tx)
            .await;
        if r.is_ok() {
            n += 1;
        }
    }
    tx.commit().await.map_err(db)?;
    // Tell displays only when something actually changed.
    let mut now_set: Vec<(String, i64, i64)> = occ.iter().map(|o| (o.uid.clone(), o.start, o.end)).collect();
    now_set.sort();
    old.sort();
    if now_set != old {
        crate::ws::notify_room(st, room).await;
    }
    Ok(n)
}
