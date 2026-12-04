use axum::{
    routing::{get, post},
    Router,
};

use crate::{handlers, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/mfa", get(handlers::mfa::page))
        .route("/api/auth/mfa/totp/status", get(handlers::mfa::totp_status))
        .route("/api/auth/mfa/totp/setup", post(handlers::mfa::totp_setup))
        .route(
            "/api/auth/mfa/totp/confirm",
            post(handlers::mfa::totp_confirm),
        )
        .route(
            "/api/auth/mfa/totp/disable",
            post(handlers::mfa::totp_disable),
        )
}
