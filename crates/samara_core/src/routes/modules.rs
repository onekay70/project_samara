use crate::{handlers, state::AppState};
use axum::{
    routing::{get, patch},
    Router,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/modules", get(handlers::modules::page))
        .route("/api/admin/modules", get(handlers::modules::list))
        .route(
            "/api/admin/modules/:kod",
            patch(handlers::modules::set_enabled),
        )
}
