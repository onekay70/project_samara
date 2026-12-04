use sqlx::PgPool;
use std::sync::Arc;
use tokio::sync::broadcast;

use crate::{
    middleware::rate_limit::RateLimiter,
    models::NotificationEvent,
    services::{
        metrics::ProcessMetrics, modules::ModuleFlags, oidc::OidcRuntime, Mailer,
    },
};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub login_limiter: Arc<RateLimiter>,
    pub daftar_limiter: Arc<RateLimiter>,
    pub forgot_limiter: Arc<RateLimiter>,       // per-IP
    pub forgot_email_limiter: Arc<RateLimiter>, // per-emel
    pub change_pw_limiter: Arc<RateLimiter>,
    pub captcha_limiter: Arc<RateLimiter>, // GET /api/auth/captcha
    pub mailer: Mailer,
    pub notif_tx: broadcast::Sender<NotificationEvent>,
    pub captcha_secret: Arc<Vec<u8>>,
    /// Percayai `X-Forwarded-For` (hanya bila di belakang reverse proxy).
    pub trust_proxy: bool,
    /// Nama produk untuk UI / emel (dari `APP_NAME`).
    pub app_name: String,
    /// Bendera enable/disable modul (runtime).
    pub modules: ModuleFlags,
    /// OIDC SSO (Fasa O) — `None` = dinyahaktif.
    pub oidc: Option<Arc<OidcRuntime>>,
    /// Kod peranan yang wajib TOTP (contoh: `SUPER_ADMIN`). Kosong = tiada paksaan.
    pub mfa_enforce_roles: Arc<Vec<String>>,
    /// Metrik proses (Prometheus text di `/metrics`).
    pub metrics: Arc<ProcessMetrics>,
    /// Benarkan `/metrics` tanpa auth (scrape dalaman). Lalai false.
    pub metrics_public: bool,
    /// Dual-control untuk purge audit / lupus retensi.
    pub dual_control: bool,
}
