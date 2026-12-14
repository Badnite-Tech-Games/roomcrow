use rand::{Rng, RngCore};
use sha2::{Digest, Sha256};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub async fn open(dir: &Path) -> anyhow::Result<SqlitePool> {
    std::fs::create_dir_all(dir)?;
    let opts = SqliteConnectOptions::new()
        .filename(dir.join("roomcrow.db"))
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new().max_connections(5).connect_with(opts).await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// 256-bit random secret, hex encoded.
pub fn random_token() -> String {
    let mut b = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut b);
    hex::encode(b)
}

pub fn sha256(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}

/// 6-digit code not currently held by another pending device.
pub async fn unique_pairing_code(db: &SqlitePool) -> Result<String, sqlx::Error> {
    loop {
        let code = format!("{:06}", rand::thread_rng().gen_range(0..1_000_000));
        let taken: Option<i64> = sqlx::query_scalar(
            "SELECT 1 FROM devices WHERE paired = 0 AND pairing_code = ? AND pairing_expires > ?",
        )
        .bind(&code)
        .bind(now())
        .fetch_optional(db)
        .await?;
        if taken.is_none() {
            return Ok(code);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn migrations_apply_and_codes_are_six_digits() {
        let dir = std::env::temp_dir().join(format!("rd-test-{}", random_token()));
        let db = open(&dir).await.unwrap();
        let code = unique_pairing_code(&db).await.unwrap();
        assert_eq!(code.len(), 6);
        assert!(code.chars().all(|c| c.is_ascii_digit()));
        assert_eq!(sha256("a").len(), 64);
        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}
