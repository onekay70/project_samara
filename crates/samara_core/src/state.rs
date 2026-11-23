use std::sync::Arc;
use sqlx::PgPool;
use tokio::sync::broadcast;

use crate::{
    middleware::rate_limit::RateLimiter,
    models::NotificationEvent,
    services::{captcha::CaptchaStore, modules::ModuleFlags, Mailer},
};

#[derive(Clone)]
pub struct AppState {
    pub db:                  PgPool,
    pub login_limiter:       Arc<RateLimiter>,
    pub daftar_limiter:      Arc<RateLimiter>,
    pub forgot_limiter:      Arc<RateLimiter>,   // per-IP
    pub forgot_email_limiter: Arc<RateLimiter>,  // per-emel
    pub change_pw_limiter:   Arc<RateLimiter>,
    pub mailer:              Mailer,
    pub notif_tx:            broadcast::Sender<NotificationEvent>,
    pub captcha_secret:      Arc<Vec<u8>>,
    pub captcha_store:       Arc<CaptchaStore>,
    /// Percayai `X-Forwarded-For` (hanya bila di belakang reverse proxy).
    pub trust_proxy:         bool,
    /// Nama produk untuk UI / emel (dari `APP_NAME`).
    pub app_name:            String,
    /// Bendera enable/disable modul (runtime).
    pub modules:             ModuleFlags,
}
