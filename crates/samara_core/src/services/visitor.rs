use sqlx::PgPool;
use uuid::Uuid;

use crate::models::VisitorStats;

/// Update / cipta rekod sesi pelawat.
pub async fn touch(db: &PgPool, session_key: &str, ip: Option<&str>, ua: Option<&str>) {
    // UPSERT: kalau session_key wujud, update last_seen; jika tidak, insert
    let _ = sqlx::query(
        r#"INSERT INTO visitor_counters (session_key, ip_address, user_agent)
           VALUES ($1, $2, $3)
           ON CONFLICT (session_key)
           DO UPDATE SET last_seen = NOW(),
                         ip_address = COALESCE(EXCLUDED.ip_address, visitor_counters.ip_address),
                         user_agent = COALESCE(EXCLUDED.user_agent, visitor_counters.user_agent)"#,
    )
    .bind(session_key)
    .bind(ip)
    .bind(ua)
    .execute(db)
    .await;
}

/// Kira statistik pelawat untuk paparan awam.
pub async fn stats(db: &PgPool) -> Result<VisitorStats, sqlx::Error> {
    let (active_15min,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM visitor_counters
         WHERE last_seen > NOW() - INTERVAL '15 minutes'",
    )
    .fetch_one(db)
    .await?;

    let (total_unique,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM visitor_counters")
        .fetch_one(db)
        .await?;

    // Andaikan setiap rekod = 1 sesi, jadikan pageview count anggaran 1.5x
    // (boleh tingkatkan ketepatan dengan jadual pageviews berasingan nanti)
    let total_pageviews = total_unique;

    Ok(VisitorStats {
        active_15min,
        total_unique,
        total_pageviews,
    })
}

/// Jana session key baharu (UUID).
pub fn new_session_key() -> String {
    Uuid::new_v4().to_string()
}
