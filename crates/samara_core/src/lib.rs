//! `samara_core` — enjin asas SAMARA (auth, sesi, RBAC, menu, mailer, lookup).
//!
//! Aplikasi produk (`apps/samara` dan app baharu) bergantung pada crate ini dan
//! memasang modul domain melalui `app::build_app(..., extra)`.

pub mod app;
pub mod error;
pub mod handlers;
pub mod middleware;
pub mod models;
pub mod routes;
pub mod services;
pub mod state;

/// Jalankan migrasi skema enjin (folder `migrations/` dalam crate ini).
///
/// `ignore_missing`: produk boleh tambah migrasi domain dalam jadual `_sqlx_migrations`
/// yang sama; versi di luar folder enjin tidak dianggap ralat.
pub async fn run_migrations(db: &sqlx::PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    let mut migrator = sqlx::migrate!("./migrations");
    migrator.set_ignore_missing(true);
    migrator.run(db).await
}
