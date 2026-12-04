use axum::{routing::get, Router};

use crate::{handlers, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/letterhead", get(handlers::letterhead::page))
        .route(
            "/api/admin/letterhead",
            get(handlers::letterhead::admin_get).patch(handlers::letterhead::admin_update),
        )
        .route("/api/letterhead", get(handlers::letterhead::public_get))
}
