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
pub async fn run_migrations(db: &sqlx::PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(db).await
}
