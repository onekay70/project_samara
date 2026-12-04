use axum::{routing::get, Router};
use crate::{handlers, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/",                 get(handlers::public::portal))
        .route("/daftar",           get(handlers::public::daftar))
        .route("/login",            get(handlers::public::login_page))
        .route("/lupa-kata-laluan", get(handlers::public::lupa_kata_laluan))
        .route("/health",           get(handlers::health::liveness))
        .route("/health/ready",     get(handlers::health::readiness))
        .route("/metrics",          get(handlers::health::metrics_public))
}