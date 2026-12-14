use crate::{handlers, state::AppState};
use axum::{routing::get, Router};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/portal/dashboard", get(handlers::portal::dashboard_page))
        .route(
            "/kemaskini-kata-laluan",
            get(handlers::portal::kemaskini_kata_laluan_page),
        )
        .route("/api/public/stats", get(handlers::portal::public_stats))
}
