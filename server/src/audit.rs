//! Audit trail: who did what, from where. Stored in SQLite (90 days) and mirrored to the log.
use crate::{api::{Admin, R}, db::now, Shared};
use axum::{
    extract::{Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{net::IpAddr, time::Duration};

const KEEP_DAYS: i64 = 90;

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
            let _ = sqlx::query("DELETE FROM audit WHERE ts < ?").bind(now() - KEEP_DAYS * 86400).execute(&st.db).await;
            let _ = crate::look::prune_assets(&st.db).await;
            tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
        }
    });
}

#[derive(Deserialize)]
pub struct LogQuery {
    /// Action prefix, e.g. "auth.", "device.", "security."
    kind: Option<String>,
    /// Rows older than this id (paging)
    before: Option<i64>,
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

pub async fn list(_: Admin, State(st): State<Shared>, Query(q): Query<LogQuery>) -> R<Json<Vec<Row>>> {
    let prefix = format!("{}%", q.kind.unwrap_or_default().replace(['%', '_'], ""));
    let rows = sqlx::query_as(
        "SELECT id, ts, actor, ip, action, target, detail FROM audit
         WHERE action LIKE ? AND id < ? ORDER BY id DESC LIMIT 100",
    )
    .bind(prefix)
    .bind(q.before.unwrap_or(i64::MAX))
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}
