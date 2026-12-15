//! People and roles. Five roles, each a fixed set of permissions; one middleware checks the
//! permission a route needs, so handlers stay unchanged and new routes under a known prefix are covered.
use crate::{
    api::{bad, blocking_hash, session_user, ApiError, Admin, R},
    db::now,
    Shared,
};
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{
    extract::{Path, Request, State},
    http::{Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Perm {
    Read,
    Events,
    Rooms,
    Screens,
    Settings,
    Integrations,
    Logs,
    Users,
}

pub const ROLES: [&str; 5] = ["owner", "admin", "operator", "technician", "viewer"];

/// owner: everything. admin: everything, but cannot manage owners/admins.
/// operator (front desk): meetings only. technician: screens and logs. viewer: read only.
pub fn allows(role: &str, p: Perm) -> bool {
    use Perm::*;
    match role {
        "owner" | "admin" => true,
        "operator" => matches!(p, Read | Events),
        "technician" => matches!(p, Read | Screens | Logs),
        "viewer" => matches!(p, Read),
        _ => false,
    }
}

pub fn perm_names(role: &str) -> Vec<&'static str> {
    use Perm::*;
    [(Read, "read"), (Events, "events"), (Rooms, "rooms"), (Screens, "screens"), (Settings, "settings"), (Integrations, "integrations"), (Logs, "logs"), (Users, "users")]
        .into_iter()
        .filter(|(p, _)| allows(role, *p))
        .map(|(_, n)| n)
        .collect()
}

/// The permission an admin-API request needs; None = not covered here (public or device routes).
fn required(m: &Method, path: &str) -> Option<Perm> {
    use Perm::*;
    let rest = path.strip_prefix("/api/")?;
    let seg: Vec<&str> = rest.split('/').collect();
    let read = m == Method::GET || m == Method::HEAD;
    Some(match seg[0] {
        "users" => Users,
        "integrations" => Integrations,
        // Backup holds password hashes; system info shows paths.
        "system" | "backup" => Settings,
        "audit" => Logs,
        "settings" | "look" => if read { Read } else { Settings },
        "branding" => if read { return None } else { Settings },
        "assets" => if read { return None } else { Events },
        "rooms" => match (seg.get(2).copied(), read) {
            (_, true) => Read,
            (Some("events"), false) => Events,
            (Some("look"), false) => Settings,
            _ => Rooms,
        },
        "events" => Events,
        // Screenshots show what is on the door, possibly a private meeting: screen managers only.
        "devices" => if read && seg.get(2) != Some(&"screenshot") { Read } else { Screens },
        "pair" | "command" => Screens,
        "pending" | "schedule" => Read,
        _ => return None,
    })
}

pub async fn rbac(State(st): State<Shared>, req: Request, next: Next) -> Response {
    if let Some(p) = required(req.method(), req.uri().path()) {
        // No session: the handler's own extractor answers 401. A session without the permission: 403.
        match session_user(&st, req.headers()).await {
            Ok(Some(u)) if !allows(&u.role, p) => return ApiError(StatusCode::FORBIDDEN, "bu işlem için yetkiniz yok").into_response(),
            Err(e) => return e.into_response(),
            _ => {}
        }
    }
    next.run(req).await
}

pub async fn hash(pw: String) -> R<String> {
    blocking_hash(move || {
        let salt = SaltString::generate(&mut OsRng);
        Argon2::default().hash_password(pw.as_bytes(), &salt).map(|h| h.to_string())
    })
    .await?
    .map_err(|_| ApiError(StatusCode::INTERNAL_SERVER_ERROR, "şifre işlenemedi"))
}

pub async fn verify(hash: String, pw: String) -> R<bool> {
    blocking_hash(move || PasswordHash::new(&hash).is_ok_and(|ph| Argon2::default().verify_password(pw.as_bytes(), &ph).is_ok())).await
}

#[derive(Serialize, sqlx::FromRow)]
pub struct UserRow {
    id: i64,
    username: String,
    display_name: Option<String>,
    email: Option<String>,
    role: String,
    active: bool,
    created_at: i64,
    last_login: Option<i64>,
}

pub fn clean_username(s: &str) -> R<String> {
    let u = s.trim().to_lowercase();
    let ok = (3..=32).contains(&u.len()) && u.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    if ok { Ok(u) } else { Err(bad("kullanıcı adı 3–32 karakter: harf, rakam, . _ -")) }
}

fn clean_opt(s: Option<String>, max: usize) -> R<Option<String>> {
    match s.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(v) if v.chars().count() > max => Err(bad("çok uzun")),
        other => Ok(other.map(String::from)),
    }
}

fn clean_email(s: Option<String>) -> R<Option<String>> {
    let e = clean_opt(s, 120)?;
    match e {
        Some(v) if !(v.contains('@') && !v.contains(char::is_whitespace)) => Err(bad("geçersiz e-posta")),
        other => Ok(other),
    }
}

/// Only the owner manages owners and admins.
fn can_manage(actor: &str, target_role: &str) -> bool {
    actor == "owner" || !matches!(target_role, "owner" | "admin")
}

pub async fn me(a: Admin) -> Json<Value> {
    Json(json!({
        "id": a.user_id, "username": a.username, "display_name": a.display_name, "role": a.role, "perms": perm_names(&a.role),
    }))
}

pub async fn list(_: Admin, State(st): State<Shared>) -> R<Json<Vec<UserRow>>> {
    let rows = sqlx::query_as("SELECT id, username, display_name, email, role, active, created_at, last_login FROM users ORDER BY username")
        .fetch_all(&st.db)
        .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
pub struct NewUser {
    username: String,
    display_name: Option<String>,
    email: Option<String>,
    role: String,
    password: String,
}

pub async fn create(a: Admin, State(st): State<Shared>, Json(r): Json<NewUser>) -> R<Json<Value>> {
    if !ROLES.contains(&r.role.as_str()) {
        return Err(bad("geçersiz rol"));
    }
    if !can_manage(&a.role, &r.role) {
        return Err(ApiError(StatusCode::FORBIDDEN, "bu işlem için yetkiniz yok"));
    }
    if r.password.chars().count() < 8 {
        return Err(bad("şifre en az 8 karakter olmalı"));
    }
    let username = clean_username(&r.username)?;
    let hash = hash(r.password).await?;
    let id: Option<i64> = sqlx::query_scalar(
        "INSERT INTO users (username, display_name, email, password_hash, role, created_at) VALUES (?, ?, ?, ?, ?, ?)
         ON CONFLICT(username) DO NOTHING RETURNING id",
    )
    .bind(&username)
    .bind(clean_opt(r.display_name, 80)?)
    .bind(clean_email(r.email)?)
    .bind(hash)
    .bind(&r.role)
    .bind(now())
    .fetch_optional(&st.db)
    .await?;
    let id = id.ok_or(ApiError(StatusCode::CONFLICT, "bu kullanıcı adı kullanılıyor"))?;
    a.log(&st, "user.create", Some(&username), json!({ "role": r.role })).await;
    Ok(Json(json!({ "id": id })))
}

#[derive(Deserialize)]
pub struct EditUser {
    display_name: Option<String>,
    email: Option<String>,
    role: Option<String>,
    active: Option<bool>,
    password: Option<String>,
}

async fn target(st: &Shared, id: i64) -> R<(String, String)> {
    let row: Option<(String, String)> = sqlx::query_as("SELECT username, role FROM users WHERE id = ?").bind(id).fetch_optional(&st.db).await?;
    row.ok_or(ApiError(StatusCode::NOT_FOUND, "bulunamadı"))
}

/// Refuses anything that would leave the server without an active owner.
async fn keeps_an_owner(st: &Shared, id: i64) -> R<bool> {
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE role = 'owner' AND active = 1 AND id != ?").bind(id).fetch_one(&st.db).await?;
    Ok(n > 0)
}

async fn drop_sessions(st: &Shared, id: i64) -> R<()> {
    sqlx::query("DELETE FROM sessions WHERE user_id = ?").bind(id).execute(&st.db).await?;
    Ok(())
}

const UPDATE_SQL: &str =
    "UPDATE users SET display_name = ?, email = ?, role = ?, active = COALESCE(?, active), password_hash = COALESCE(?, password_hash) WHERE id = ?
       AND role = ? AND (NOT ? OR EXISTS (SELECT 1 FROM users o WHERE o.role = 'owner' AND o.active = 1 AND o.id != users.id))";

pub async fn update(a: Admin, State(st): State<Shared>, Path(id): Path<i64>, Json(r): Json<EditUser>) -> R<Json<Value>> {
    let (name, role) = target(&st, id).await?;
    let new_role = r.role.clone().unwrap_or_else(|| role.clone());
    if !ROLES.contains(&new_role.as_str()) {
        return Err(bad("geçersiz rol"));
    }
    if !can_manage(&a.role, &role) || !can_manage(&a.role, &new_role) {
        return Err(ApiError(StatusCode::FORBIDDEN, "bu işlem için yetkiniz yok"));
    }
    let own = id == a.user_id;
    if own && (new_role != role || r.active == Some(false)) {
        return Err(bad("kendi rolünüzü ya da durumunuzu değiştiremezsiniz"));
    }
    let loses_owner = role == "owner" && (new_role != "owner" || r.active == Some(false));
    if loses_owner && !keeps_an_owner(&st, id).await? {
        return Err(bad("en az bir etkin sahip kalmalı"));
    }
    let mut hash = None;
    if let Some(p) = r.password.filter(|p| !p.is_empty()) {
        if own {
            return Err(bad("kendi şifrenizi anahtar simgesinden değiştirin"));
        }
        if p.chars().count() < 8 {
            return Err(bad("şifre en az 8 karakter olmalı"));
        }
        hash = Some(self::hash(p).await?);
    }
    // The owner check is repeated inside the statement: two owners demoting each other at the same
    // time both pass the check above. `role = ?` refuses a write based on a role changed meanwhile.
    let n = sqlx::query(UPDATE_SQL)
    .bind(match r.display_name { Some(v) => clean_opt(Some(v), 80)?, None => sqlx::query_scalar("SELECT display_name FROM users WHERE id = ?").bind(id).fetch_one(&st.db).await? })
    .bind(match r.email { Some(v) => clean_email(Some(v))?, None => sqlx::query_scalar("SELECT email FROM users WHERE id = ?").bind(id).fetch_one(&st.db).await? })
    .bind(&new_role)
    .bind(r.active)
    .bind(&hash)
    .bind(id)
    .bind(&role)
    .bind(loses_owner)
    .execute(&st.db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(ApiError(StatusCode::CONFLICT, "kullanıcı bu arada değişti, sayfayı yenileyin"));
    }
    if hash.is_some() || new_role != role || r.active == Some(false) {
        drop_sessions(&st, id).await?;
    }
    a.log(&st, "user.update", Some(&name), json!({ "role": new_role, "active": r.active, "password_changed": hash.is_some() })).await;
    Ok(Json(json!({ "ok": true })))
}

pub async fn remove(a: Admin, State(st): State<Shared>, Path(id): Path<i64>) -> R<Json<Value>> {
    let (name, role) = target(&st, id).await?;
    if id == a.user_id {
        return Err(bad("kendinizi silemezsiniz"));
    }
    if !can_manage(&a.role, &role) {
        return Err(ApiError(StatusCode::FORBIDDEN, "bu işlem için yetkiniz yok"));
    }
    if role == "owner" && !keeps_an_owner(&st, id).await? {
        return Err(bad("en az bir etkin sahip kalmalı"));
    }
    // Same atomic guard as in `update`; sessions go only once the row is really gone.
    let n = sqlx::query(
        "DELETE FROM users WHERE id = ? AND role = ? AND (role != 'owner' OR EXISTS (SELECT 1 FROM users o WHERE o.role = 'owner' AND o.active = 1 AND o.id != users.id))",
    )
    .bind(id)
    .bind(&role)
    .execute(&st.db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(ApiError(StatusCode::CONFLICT, "kullanıcı bu arada değişti, sayfayı yenileyin"));
    }
    drop_sessions(&st, id).await?;
    a.log(&st, "user.delete", Some(&name), Value::Null).await;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct PwChange {
    current: String,
    new: String,
}

/// Anyone may change their own password; other sessions of that user end.
pub async fn change_password(a: Admin, State(st): State<Shared>, Json(r): Json<PwChange>) -> R<Json<Value>> {
    if r.new.chars().count() < 8 {
        return Err(bad("şifre en az 8 karakter olmalı"));
    }
    let stored: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = ?").bind(a.user_id).fetch_one(&st.db).await?;
    if !verify(stored, r.current).await? {
        tokio::time::sleep(std::time::Duration::from_millis(800)).await;
        return Err(ApiError(StatusCode::FORBIDDEN, "şifre yanlış"));
    }
    let h = hash(r.new).await?;
    sqlx::query("UPDATE users SET password_hash = ? WHERE id = ?").bind(h).bind(a.user_id).execute(&st.db).await?;
    drop_sessions(&st, a.user_id).await?;
    a.log(&st, "user.password", Some(&a.username), Value::Null).await;
    Ok(Json(json!({ "ok": true })))
}

/// `roomcrow --reset-password [USER]`: whoever can read the data folder may set a new password.
pub async fn reset_cli(dir: &std::path::Path, user: &str) -> anyhow::Result<()> {
    use argon2::password_hash::rand_core::RngCore;
    let db = crate::db::open(dir).await?;
    let row: Option<(i64, String)> = if user.is_empty() {
        sqlx::query_as("SELECT id, username FROM users WHERE role='owner' AND active=1 ORDER BY id LIMIT 1").fetch_optional(&db).await?
    } else {
        sqlx::query_as("SELECT id, username FROM users WHERE username=? COLLATE NOCASE").bind(user).fetch_optional(&db).await?
    };
    let Some((id, name)) = row else { anyhow::bail!("kullanıcı bulunamadı / user not found") };
    const ALPHA: &[u8] = b"abcdefghjkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut raw = [0u8; 14];
    OsRng.fill_bytes(&mut raw);
    let pw: String = raw.iter().map(|b| ALPHA[*b as usize % ALPHA.len()] as char).collect();
    let h = hash(pw.clone()).await.map_err(|_| anyhow::anyhow!("hash"))?;
    sqlx::query("UPDATE users SET password_hash=?, active=1 WHERE id=?").bind(h).bind(id).execute(&db).await?;
    sqlx::query("DELETE FROM sessions WHERE user_id=?").bind(id).execute(&db).await?;
    sqlx::query("INSERT INTO audit (ts, actor, ip, action, target, detail) VALUES (?, 'sistem', NULL, 'user.password_reset_cli', ?, NULL)")
        .bind(now()).bind(&name).execute(&db).await?;
    println!("\nKullanıcı / User: {name}\nYeni şifre / New password: {pw}\n\nGiriş yapınca şifrenizi değiştirin. / Change it after signing in.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn owners_demoting_each_other_keep_one() {
        let dir = std::env::temp_dir().join(format!("rc-users-{}", crate::db::random_token()));
        let db = crate::db::open(&dir).await.unwrap();
        for (id, n) in [(1, "a"), (2, "b")] {
            sqlx::query("INSERT INTO users (id, username, password_hash, role, created_at) VALUES (?, ?, 'x', 'owner', 0)").bind(id).bind(n).execute(&db).await.unwrap();
        }
        // Both requests passed `keeps_an_owner` before either wrote: only the first write may land.
        let demote = |id: i64| sqlx::query(UPDATE_SQL).bind(None::<String>).bind(None::<String>).bind("admin").bind(None::<bool>).bind(None::<String>).bind(id).bind("owner").bind(true).execute(&db);
        assert_eq!(demote(2).await.unwrap().rows_affected(), 1);
        assert_eq!(demote(1).await.unwrap().rows_affected(), 0);
        let owners: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE role = 'owner'").fetch_one(&db).await.unwrap();
        assert_eq!(owners, 1);
        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}
