//! CSV export and import of meetings: room, title, organizer, start, end.
use super::{book, clean_title, hooks::emit_booking, BookErr, NewEvent};
use crate::{
    api::{bad, Admin, R},
    db::now,
    Shared,
};
use axum::{
    extract::{Query, State},
    http::header,
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, NaiveDate, NaiveDateTime};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;

const MAX_ROWS: usize = 1000;

/// Quote a cell; a leading = + - @ would run as a formula in a spreadsheet, so it is defused.
fn cell(s: &str) -> String {
    let s = if s.starts_with(['=', '+', '-', '@']) { format!("'{s}") } else { s.to_string() };
    if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}

/// Records of cells; the delimiter (comma, semicolon or tab) is taken from the header line.
pub(crate) fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let text = text.trim_start_matches('\u{feff}');
    let first = text.lines().next().unwrap_or("");
    let delim = [',', ';', '\t'].into_iter().max_by_key(|d| first.matches(*d).count()).unwrap_or(',');
    let (mut rows, mut row, mut cur, mut q) = (vec![], vec![], String::new(), false);
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if q && it.peek() == Some(&'"') => {
                cur.push('"');
                it.next();
            }
            '"' => q = !q,
            c if c == delim && !q => row.push(std::mem::take(&mut cur)),
            '\r' if !q => {}
            '\n' if !q => {
                row.push(std::mem::take(&mut cur));
                rows.push(std::mem::take(&mut row));
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() || !row.is_empty() {
        row.push(cur);
        rows.push(row);
    }
    rows.retain(|r| r.iter().any(|c| !c.trim().is_empty()));
    rows
}

/// Unix seconds, RFC 3339, or local "YYYY-MM-DD HH:MM" / "DD.MM.YYYY HH:MM" at `tz` minutes east of UTC.
pub(crate) fn parse_time(s: &str, tz: i64) -> Option<i64> {
    let s = s.trim();
    if let Ok(n) = s.parse::<i64>() {
        return (n > 100_000_000).then_some(n);
    }
    if let Ok(d) = DateTime::parse_from_rfc3339(s) {
        return Some(d.timestamp());
    }
    let n = ["%Y-%m-%d %H:%M", "%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M", "%d.%m.%Y %H:%M", "%d/%m/%Y %H:%M"]
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(s, f).ok())?;
    Some(n.and_utc().timestamp() - tz * 60)
}

fn fmt_local(t: i64, tz: i64) -> String {
    DateTime::from_timestamp(t + tz * 60, 0).map(|d| d.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default()
}

#[derive(Deserialize)]
pub struct ExportQ {
    from: String,
    to: String,
    #[serde(default)]
    tz: i64,
}

fn day_or_time(s: &str, tz: i64) -> Option<i64> {
    parse_time(s, tz).or_else(|| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok().map(|d| d.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp() - tz * 60))
}

pub async fn export(a: Admin, State(st): State<Shared>, Query(q): Query<ExportQ>) -> R<Response> {
    let tz = q.tz.clamp(-840, 840);
    let (from, to) = (day_or_time(&q.from, tz).ok_or(bad("tarih geçersiz"))?, day_or_time(&q.to, tz).ok_or(bad("tarih geçersiz"))?);
    if to <= from || to - from > 366 * 86400 {
        return Err(bad("en fazla 1 yıllık aralık"));
    }
    // Calendar imports are left out: they would come back as duplicates on import.
    let rows: Vec<(String, String, Option<String>, i64, i64)> = sqlx::query_as(
        "SELECT r.name, e.title, e.organizer, e.starts_at, e.ends_at FROM events e JOIN rooms r ON r.id = e.room_id
         WHERE e.source IS NOT 'ics' AND e.starts_at < ? AND e.ends_at > ? ORDER BY e.starts_at, r.name LIMIT 20000",
    )
    .bind(to)
    .bind(from)
    .fetch_all(&st.db)
    .await?;
    let mut out = String::from("\u{feff}room,title,organizer,start,end\r\n");
    for (room, title, org, s, e) in &rows {
        out += &format!("{},{},{},{},{}\r\n", cell(room), cell(title), cell(org.as_deref().unwrap_or("")), fmt_local(*s, tz), fmt_local(*e, tz));
    }
    a.log(&st, "integration.csv_export", None, json!({ "rows": rows.len() })).await;
    Ok(([(header::CONTENT_TYPE, "text/csv; charset=utf-8"), (header::CONTENT_DISPOSITION, "attachment; filename=\"roomcrow-meetings.csv\"")], out).into_response())
}

#[derive(Deserialize)]
pub struct ImportQ {
    #[serde(default)]
    dry: bool,
    #[serde(default)]
    tz: i64,
}

pub async fn import(a: Admin, State(st): State<Shared>, Query(q): Query<ImportQ>, body: String) -> R<Json<Value>> {
    let tz = q.tz.clamp(-840, 840);
    let mut recs = parse_csv(&body).into_iter();
    let head: Vec<String> = recs.next().ok_or(bad("dosya boş"))?.iter().map(|h| h.trim().to_lowercase()).collect();
    let col = |n: &str| head.iter().position(|h| h == n);
    let (Some(c_room), Some(c_title), Some(c_start), Some(c_end)) = (col("room"), col("title"), col("start"), col("end")) else {
        return Err(bad("başlık satırı room,title,organizer,start,end olmalı"));
    };
    let c_org = col("organizer");
    let rooms: Vec<(i64, String)> = sqlx::query_as("SELECT id, name FROM rooms").fetch_all(&st.db).await?;
    let by_name: HashMap<String, i64> = rooms.iter().map(|(i, n)| (n.to_lowercase(), *i)).collect();
    let mut accepted: Vec<(i64, i64, i64)> = vec![];
    let (mut created, mut overlap, mut errors) = (0, 0, 0);
    let mut out = vec![];
    let mut new_ids = vec![];
    for (i, r) in recs.enumerate().take(MAX_ROWS) {
        let line = i + 2;
        let get = |c: usize| r.get(c).map(|s| s.trim().trim_start_matches('\'').to_string()).unwrap_or_default();
        let (room_s, title, start_s, end_s) = (get(c_room), get(c_title), get(c_start), get(c_end));
        let org = c_org.map(get).filter(|s| !s.is_empty());
        let room = by_name.get(&room_s.to_lowercase()).copied();
        let times = parse_time(&start_s, tz).zip(parse_time(&end_s, tz));
        let status = match (room, times) {
            (None, _) => "bad_room",
            (_, None) => "bad_time",
            _ if title.is_empty() => "bad_title",
            (Some(room), Some((s, e))) => {
                if !super::valid_span(s, e) {
                    "bad_time"
                } else if accepted.iter().any(|a| a.0 == room && a.1 < e && a.2 > s) {
                    "overlap"
                } else if q.dry {
                    let busy: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM events WHERE room_id = ? AND starts_at < ? AND ends_at > ?").bind(room).bind(e).bind(s).fetch_one(&st.db).await?;
                    if busy > 0 { "overlap" } else { accepted.push((room, s, e)); "ok" }
                } else {
                    let t = clean_title(&title);
                    match book(&st, &NewEvent { room, title: &t, organizer: org.as_deref().map(clean_title).as_deref(), start: s, end: e, source: None, uid: None, seq: 0, email: None }).await {
                        Ok(id) => {
                            accepted.push((room, s, e));
                            new_ids.push((room, id));
                            "ok"
                        }
                        Err(BookErr::Conflict) => "overlap",
                        Err(BookErr::Bad) => "bad_time",
                        Err(BookErr::Db(e)) => return Err(e.into()),
                    }
                }
            }
        };
        match status {
            "ok" => created += 1,
            "overlap" => overlap += 1,
            _ => errors += 1,
        }
        if out.len() < 300 {
            out.push(json!({ "line": line, "room": room_s, "title": title, "start": start_s, "end": end_s, "status": status }));
        }
    }
    if !q.dry {
        for (room, id) in &new_ids {
            crate::ws::notify_room(&st, *room).await;
            emit_booking(&st, "booking.created", *id);
        }
        a.log(&st, "integration.csv_import", None, json!({ "created": created, "overlap": overlap, "errors": errors })).await;
    }
    let _ = now();
    Ok(Json(json!({ "dry": q.dry, "ok": created, "overlap": overlap, "errors": errors, "rows": out })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoting_and_formula_guard() {
        assert_eq!(cell("a,b"), "\"a,b\"");
        assert_eq!(cell("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(cell("=SUM(A1)"), "'=SUM(A1)");
    }

    #[test]
    fn parses_semicolon_quotes_and_bom() {
        let r = parse_csv("\u{feff}room;title;start;end\r\nOda A;\"Plan; \"\"x\"\"\";2026-01-05 09:00;2026-01-05 10:00\r\n\r\n");
        assert_eq!(r.len(), 2);
        assert_eq!(r[1][1], "Plan; \"x\"");
    }

    #[test]
    fn times_with_offset() {
        // 09:00 in UTC+3 is 06:00 UTC.
        assert_eq!(parse_time("2026-01-05 09:00", 180), parse_time("2026-01-05T06:00:00Z", 0));
        assert_eq!(parse_time("05.01.2026 09:00", 0), parse_time("2026-01-05 09:00", 0));
        assert_eq!(fmt_local(parse_time("2026-01-05 09:00", 180).unwrap(), 180), "2026-01-05 09:00");
        assert!(parse_time("garbage", 0).is_none());
    }
}
