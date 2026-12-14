//! Audit trail: who did what, from where. Stored in SQLite (90 days) and mirrored to the log.
use crate::{api::{Admin, R}, db::now, Shared};
use axum::{
    extract::{Query, State},
    http::header,
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{net::IpAddr, time::Duration};


/// Never fails the caller: losing an audit row must not break the action itself.
pub async fn record(st: &Shared, actor: &str, ip: Option<IpAddr>, action: &str, target: Option<&str>, detail: Value) {
    let ip_s = ip.map(|i| i.to_string());
    tracing::info!(target: "audit", actor, ip = ip_s.as_deref().unwrap_or("-"), action, target = target.unwrap_or("-"), %detail);
    let detail = (!detail.is_null()).then(|| detail.to_string());
    if let Err(e) = sqlx::query("INSERT INTO audit (ts, actor, ip, action, target, detail) VALUES (?, ?, ?, ?, ?, ?)")
        .bind(now())
        .bind(actor)
        .bind(ip_s)
        .bind(action)
        .bind(target)
        .bind(detail)
        .execute(&st.db)
        .await
    {
        tracing::error!("audit yazılamadı: {e}");
    }
}

pub fn spawn_prune(st: Shared) {
    tokio::spawn(async move {
        loop {
            let _ = sqlx::query("DELETE FROM audit WHERE ts < ?").bind(now() - crate::branding::audit_keep_days(&st.db).await * 86400).execute(&st.db).await;
            let _ = crate::look::prune_assets(&st.db).await;
            tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
        }
    });
}

#[derive(Deserialize)]
pub struct LogQuery {
    q: Option<String>,
    category: Option<String>,
    actor: Option<String>,
    action: Option<String>,
    ip: Option<String>,
    /// info | warn | error
    level: Option<String>,
    from: Option<i64>,
    to: Option<i64>,
    limit: Option<i64>,
    /// Rows older than this id (paging)
    before: Option<i64>,
    /// Chart bucket in seconds (3600 or 86400)
    bucket: Option<i64>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Row {
    id: i64,
    ts: i64,
    actor: String,
    ip: Option<String>,
    action: String,
    target: Option<String>,
    detail: Option<String>,
}

const WARN: &str = "(action LIKE '%\\_failed' ESCAPE '\\' OR action IN ('security.rate_limited','security.blocked'))";
const ERR: &str = "action LIKE '%error'";

fn category_sql(c: &str) -> Option<&'static str> {
    Some(match c {
        "auth" => "action LIKE 'auth.%'",
        "rooms" => "action LIKE 'room.%'",
        "meetings" => "action LIKE 'event.%'",
        "screens" => "(action LIKE 'device.%' OR action LIKE 'command.%')",
        "users" => "action LIKE 'user.%'",
        "settings" => "action LIKE 'settings.%'",
        "integrations" => "(action LIKE 'integration.%' OR action LIKE 'webhook.%' OR action LIKE 'mail.%' OR action LIKE 'ics.%')",
        "security" => "action LIKE 'security.%'",
        "system" => "action LIKE 'server.%'",
        _ => return None,
    })
}

fn category_of(action: &str) -> &'static str {
    match action.split('.').next().unwrap_or("") {
        "auth" => "auth",
        "room" => "rooms",
        "event" => "meetings",
        "device" | "command" => "screens",
        "user" => "users",
        "settings" => "settings",
        "integration" | "webhook" | "mail" | "ics" => "integrations",
        "security" => "security",
        _ => "system",
    }
}

fn like(s: &str) -> String {
    format!("%{}%", s.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"))
}

type Qb<'a> = sqlx::QueryBuilder<'a, sqlx::Sqlite>;

/// Appends " WHERE ..." for the filters. `facets` leaves out category/actor/action/ip so dropdowns and chip counts stay complete.
fn filters<'a>(b: &mut Qb<'a>, q: &'a LogQuery, facets: bool) {
    b.push(" WHERE 1=1");
    if let Some(f) = q.from {
        b.push(" AND ts >= ").push_bind(f);
    }
    if let Some(t) = q.to {
        b.push(" AND ts <= ").push_bind(t);
    }
    match q.level.as_deref() {
        Some("error") => {
            b.push(format!(" AND {ERR}"));
        }
        Some("warn") => {
            b.push(format!(" AND ({WARN} OR {ERR})"));
        }
        Some("info") => {
            b.push(format!(" AND NOT ({WARN} OR {ERR})"));
        }
        _ => {}
    }
    if let Some(s) = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let l = like(s);
        b.push(" AND (actor LIKE ").push_bind(l.clone()).push(" ESCAPE '\\' OR action LIKE ").push_bind(l.clone());
        b.push(" ESCAPE '\\' OR IFNULL(target,'') LIKE ").push_bind(l.clone()).push(" ESCAPE '\\' OR IFNULL(detail,'') LIKE ").push_bind(l);
        b.push(" ESCAPE '\\')");
    }
    if facets {
        return;
    }
    if let Some(c) = q.category.as_deref().and_then(category_sql) {
        b.push(format!(" AND {c}"));
    }
    if let Some(a) = q.actor.as_deref().filter(|s| !s.is_empty()) {
        b.push(" AND actor = ").push_bind(a);
    }
    if let Some(a) = q.action.as_deref().filter(|s| !s.is_empty()) {
        b.push(" AND action = ").push_bind(a);
    }
    if let Some(i) = q.ip.as_deref().filter(|s| !s.is_empty()) {
        b.push(" AND ip = ").push_bind(i);
    }
}

const COLS: &str = "SELECT id, ts, actor, ip, action, target, detail FROM audit";

pub async fn list(_: Admin, State(st): State<Shared>, Query(q): Query<LogQuery>) -> R<Json<Value>> {
    let limit = q.limit.unwrap_or(50).clamp(1, 200);
    let mut b = Qb::new(COLS);
    filters(&mut b, &q, false);
    if let Some(id) = q.before {
        b.push(" AND id < ").push_bind(id);
    }
    b.push(" ORDER BY id DESC LIMIT ").push_bind(limit);
    let items: Vec<Row> = b.build_query_as().fetch_all(&st.db).await?;
    let next = (items.len() as i64 == limit).then(|| items.last().map(|r| r.id)).flatten();
    let mut out = json!({ "items": items, "next": next });
    // Totals, chart and facets are computed once per filter (first page only).
    if q.before.is_none() {
        let mut b = Qb::new("SELECT COUNT(*), COUNT(DISTINCT CASE WHEN actor NOT IN ('anon','sistem') AND actor NOT LIKE 'ekran:%' THEN actor END), IFNULL(SUM(action='auth.login_failed'),0), IFNULL(SUM(action='device.error'),0) FROM audit");
        filters(&mut b, &q, false);
        let (total, people, failed, errors): (i64, i64, i64, i64) = b.build_query_as().fetch_one(&st.db).await?;
        let bucket = if q.bucket == Some(3600) { 3600 } else { 86400 };
        let mut b = Qb::new("SELECT ts / ");
        b.push_bind(bucket).push(" * ").push_bind(bucket).push(", COUNT(*) FROM audit");
        filters(&mut b, &q, false);
        b.push(" GROUP BY 1 ORDER BY 1");
        let buckets: Vec<(i64, i64)> = b.build_query_as().fetch_all(&st.db).await?;
        let facet = |col: &'static str| {
            let mut b = Qb::new(format!("SELECT {col}, COUNT(*) FROM audit"));
            filters(&mut b, &q, true);
            b.push(format!(" AND {col} IS NOT NULL GROUP BY 1 ORDER BY 2 DESC LIMIT 200"));
            b
        };
        let mut actions: Vec<(String, i64)> = facet("action").build_query_as().fetch_all(&st.db).await?;
        actions.sort();
        let actors: Vec<(String, i64)> = facet("actor").build_query_as().fetch_all(&st.db).await?;
        let ips: Vec<(String, i64)> = facet("ip").build_query_as().fetch_all(&st.db).await?;
        let mut cats = std::collections::BTreeMap::<&str, i64>::new();
        for (a, n) in &actions {
            *cats.entry(category_of(a)).or_default() += n;
        }
        out["stats"] = json!({ "total": total, "people": people, "failed_logins": failed, "screen_errors": errors,
            "bucket": bucket, "buckets": buckets, "categories": cats, "actions": actions, "actors": actors, "ips": ips });
    }
    Ok(Json(out))
}

fn csv_cell(s: &str) -> String {
    let s = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{s}") } else { s.to_string() };
    if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}

pub async fn export(_: Admin, State(st): State<Shared>, Query(q): Query<LogQuery>) -> R<Response> {
    let mut b = Qb::new(COLS);
    filters(&mut b, &q, false);
    b.push(" ORDER BY id DESC LIMIT 10000");
    let rows: Vec<Row> = b.build_query_as().fetch_all(&st.db).await?;
    let mut s = String::from("\u{feff}id,time_utc,actor,ip,action,target,detail\r\n");
    for r in rows {
        let t = chrono::DateTime::from_timestamp(r.ts, 0).map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string()).unwrap_or_default();
        let cells = [r.id.to_string(), t, r.actor, r.ip.unwrap_or_default(), r.action, r.target.unwrap_or_default(), r.detail.unwrap_or_default()];
        s.push_str(&cells.iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(","));
        s.push_str("\r\n");
    }
    let name = format!("attachment; filename=\"roomcrow-log-{}.csv\"", now());
    Ok(([(header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()), (header::CONTENT_DISPOSITION, name)], s).into_response())
}
