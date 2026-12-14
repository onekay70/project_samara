//! Migrasi domain app — jadual `_samara_app_migrations` (berasingan daripada enjin).

use std::time::Instant;

use sqlx::{migrate::Migrator, PgPool};

const TABLE: &str = "_samara_app_migrations";

async fn ensure_app_table(db: &PgPool) -> Result<(), sqlx::Error> {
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
    Ok(())
}

async fn sqlx_migrations_exists(db: &PgPool) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        r#"SELECT EXISTS (
             SELECT 1 FROM information_schema.tables
             WHERE table_schema = 'public' AND table_name = '_sqlx_migrations'
           )"#,
    )
    .fetch_one(db)
    .await
}

/// Pindah rekod migrasi domain keluar dari `_sqlx_migrations` (era kongsi jadual).
///
/// **Mesti dipanggil sebelum** [`crate::run_migrations`] supaya enjin tidak
/// menganggap versi domain sebagai "applied tetapi hilang".
pub async fn bridge_app_migrations(db: &PgPool, migrator: &Migrator) -> Result<(), sqlx::Error> {
    ensure_app_table(db).await?;
    if !sqlx_migrations_exists(db).await? {
        return Ok(());
    }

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
        } else {
            // Sudah dalam jadual app, tapi masih tersangkut di enjin — buang salinan enjin.
            let dangling: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM _sqlx_migrations WHERE version = $1)",
            )
            .bind(m.version)
            .fetch_one(db)
            .await?;
            if dangling {
                sqlx::query("DELETE FROM _sqlx_migrations WHERE version = $1")
                    .bind(m.version)
                    .execute(db)
                    .await?;
                tracing::info!(
                    "Migrasi domain v{} dibuang dari _sqlx_migrations (sudah dalam {TABLE})",
                    m.version
                );
            }
        }
    }

    Ok(())
}

/// Jalankan migrasi domain produk pada jadual tracking sendiri.
///
/// Panggil [`bridge_app_migrations`] dahulu (sebelum migrasi enjin), kemudian
/// fungsi ini selepas enjin siap.
pub async fn run_app_migrations(db: &PgPool, migrator: &Migrator) -> Result<(), sqlx::Error> {
    // Bridging idempoten — selamat jika sudah dipanggil sebelum enjin.
    bridge_app_migrations(db, migrator).await?;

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
        sqlx::Executor::execute(&mut *tx, m.sql.as_ref())
            .await
            .map_err(|e| {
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
        tracing::info!(
            "Migrasi domain v{} ({}) diterapkan",
            m.version,
            m.description
        );
    }

    Ok(())
}
