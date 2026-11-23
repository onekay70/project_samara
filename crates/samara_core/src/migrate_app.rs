//! Migrasi domain app — jadual `_samara_app_migrations` (berasingan daripada enjin).

use std::time::Instant;

use sqlx::{migrate::Migrator, PgPool};

const TABLE: &str = "_samara_app_migrations";

/// Jalankan migrasi domain produk pada jadual tracking sendiri.
///
/// Jika versi pernah direkod dalam `_sqlx_migrations` (era lama kongsi jadual),
/// baris dipindahkan ke `_samara_app_migrations` sekali supaya enjin boleh
/// `run_migrations` tanpa `ignore_missing`.
pub async fn run_app_migrations(db: &PgPool, migrator: &Migrator) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
CREATE TABLE IF NOT EXISTS _samara_app_migrations (
    version        BIGINT PRIMARY KEY,
    description    TEXT NOT NULL,
    installed_on   TIMESTAMPTZ NOT NULL DEFAULT now(),
    success        BOOLEAN NOT NULL,
    checksum       BYTEA NOT NULL,
    execution_time BIGINT NOT NULL
)"#,
    )
    .execute(db)
    .await?;

    // Bridging: pindah rekod domain yang tersangkut di jadual enjin
    for m in migrator.iter() {
        if m.migration_type.is_down_migration() {
            continue;
        }
        let moved = sqlx::query(
            r#"
INSERT INTO _samara_app_migrations (version, description, installed_on, success, checksum, execution_time)
SELECT version, description, installed_on, success, checksum, execution_time
  FROM _sqlx_migrations
 WHERE version = $1
ON CONFLICT (version) DO NOTHING
"#,
        )
        .bind(m.version)
        .execute(db)
        .await?
        .rows_affected();

        if moved > 0 {
            sqlx::query("DELETE FROM _sqlx_migrations WHERE version = $1")
                .bind(m.version)
                .execute(db)
                .await?;
            tracing::info!(
                "Migrasi domain v{} dipindah ke {TABLE} (dari _sqlx_migrations)",
                m.version
            );
        }
    }

    let applied: Vec<(i64, Vec<u8>)> = sqlx::query_as(
        "SELECT version, checksum FROM _samara_app_migrations WHERE success ORDER BY version",
    )
    .fetch_all(db)
    .await?;

    for m in migrator.iter() {
        if m.migration_type.is_down_migration() {
            continue;
        }
        if let Some((_, checksum)) = applied.iter().find(|(v, _)| *v == m.version) {
            if checksum.as_slice() != m.checksum.as_ref() {
                return Err(sqlx::Error::Protocol(format!(
                    "checksum migrasi app v{} tidak sepadan",
                    m.version
                )));
            }
            continue;
        }

        let start = Instant::now();
        let mut tx = db.begin().await?;
        sqlx::Executor::execute(&mut *tx, m.sql.as_ref()).await.map_err(|e| {
            sqlx::Error::Protocol(format!("gagal jalankan migrasi app v{}: {e}", m.version))
        })?;
        let elapsed = start.elapsed().as_nanos().min(i64::MAX as u128) as i64;
        sqlx::query(
            r#"
INSERT INTO _samara_app_migrations (version, description, success, checksum, execution_time)
VALUES ($1, $2, TRUE, $3, $4)
"#,
        )
        .bind(m.version)
        .bind(m.description.as_ref())
        .bind(m.checksum.as_ref())
        .bind(elapsed)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        tracing::info!("Migrasi domain v{} ({}) diterapkan", m.version, m.description);
    }

    Ok(())
}
