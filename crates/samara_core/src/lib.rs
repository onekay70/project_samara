//! `samara_core` — enjin asas SAMARA (auth, sesi, RBAC, menu, mailer, lookup).
//!
//! Aplikasi produk (`apps/samara` dan app baharu) bergantung pada crate ini dan
//! memasang modul domain melalui `app::build_app(..., extra)`.

pub mod app;
pub mod error;
pub mod handlers;
pub mod middleware;
pub mod migrate_app;
pub mod models;
pub mod routes;
pub mod services;
pub mod state;

/// Versi semantik crate enjin (`CARGO_PKG_VERSION`).
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Jalankan migrasi skema enjin (folder `migrations/` dalam crate ini).
/// Hanya fail enjin — migrasi domain guna [`run_app_migrations`].
///
/// Panggil [`bridge_app_migrations`] **sebelum** ini jika app ada folder
/// `migrations/` domain (elak ralat "previously applied but is missing").
pub async fn run_migrations(db: &sqlx::PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(db).await
}

/// Pindah rekod domain keluar `_sqlx_migrations` — sebelum [`run_migrations`].
pub use migrate_app::bridge_app_migrations;
/// Jalankan migrasi domain app pada jadual `_samara_app_migrations`.
pub use migrate_app::run_app_migrations;
