use axum::{routing::get, Router};
use crate::{handlers, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/menus/me", get(handlers::menu::my_menu))
}