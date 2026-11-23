use axum::{routing::get, Router};
use crate::{handlers, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/realtime/notifications", get(handlers::realtime::notif_stream))
}