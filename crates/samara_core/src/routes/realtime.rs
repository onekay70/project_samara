use crate::{handlers, state::AppState};
use axum::{routing::get, Router};

pub fn router() -> Router<AppState> {
    Router::new().route(
        "/api/realtime/notifications",
        get(handlers::realtime::notif_stream),
    )
}
