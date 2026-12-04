//! Penahanan audit/mail automatik mengikut polisi `system_retention`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use tracing::{info, warn};

use crate::error::AppError;

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct RetentionPolicy {
    pub id: i16,
    pub enabled: bool,
    pub audit_days: i32,
    pub mail_days: i32,
    pub last_run_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateRetention {
    pub enabled: Option<bool>,
    pub audit_days: Option<i32>,
    pub mail_days: Option<i32>,
}

#[derive(Debug, Serialize)]
pub struct RetentionRunResult {
    pub audit_deleted: u64,
    pub mail_deleted: u64,
    pub audit_days: i32,
    pub mail_days: i32,
}

const SELECT: &str = r#"
    SELECT id, enabled, audit_days, mail_days, last_run_at, updated_at
    FROM system_retention WHERE id = 1
"#;

pub async fn load(db: &PgPool) -> Result<RetentionPolicy, AppError> {
    Ok(sqlx::query_as(SELECT).fetch_one(db).await?)
}

pub async fn update(db: &PgPool, p: UpdateRetention) -> Result<RetentionPolicy, AppError> {
    let audit_days = p.audit_days.map(|d| d.max(30));
    let mail_days = p.mail_days.map(|d| d.max(30));
    Ok(sqlx::query_as(
        r#"UPDATE system_retention SET
             enabled = COALESCE($1, enabled),
             audit_days = COALESCE($2, audit_days),
             mail_days = COALESCE($3, mail_days),
             updated_at = NOW()
           WHERE id = 1
           RETURNING id, enabled, audit_days, mail_days, last_run_at, updated_at"#,
    )
    .bind(p.enabled)
    .bind(audit_days)
    .bind(mail_days)
    .fetch_one(db)
    .await?)
}

pub async fn run_once(db: &PgPool) -> Result<RetentionRunResult, AppError> {
    let pol = load(db).await?;
    let audit_deleted = sqlx::query(
        "DELETE FROM audit_trails WHERE created_at < NOW() - ($1::text || ' days')::interval",
    )
    .bind(pol.audit_days.to_string())
    .execute(db)
    .await?
    .rows_affected();
    let mail_deleted = sqlx::query(
        "DELETE FROM mail_logs WHERE created_at < NOW() - ($1::text || ' days')::interval",
    )
    .bind(pol.mail_days.to_string())
    .execute(db)
    .await?
    .rows_affected();

    sqlx::query("UPDATE system_retention SET last_run_at = NOW(), updated_at = NOW() WHERE id = 1")
        .execute(db)
        .await?;

    Ok(RetentionRunResult {
        audit_deleted,
        mail_deleted,
        audit_days: pol.audit_days,
        mail_days: pol.mail_days,
    })
}

/// Latar belakang: semak setiap 6 jam; jalan jika enabled.
pub fn spawn_loop(db: PgPool) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(6 * 3600));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            ticker.tick().await;
            match load(&db).await {
                Ok(pol) if pol.enabled => match run_once(&db).await {
                    Ok(r) => info!(
                        audit = r.audit_deleted,
                        mail = r.mail_deleted,
                        "Penahanan automatik selesai"
                    ),
                    Err(e) => warn!("Penahanan automatik gagal: {e}"),
                },
                Ok(_) => {}
                Err(e) => warn!("Gagal baca polisi penahanan: {e}"),
            }
        }
    });
}
