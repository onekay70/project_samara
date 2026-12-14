use crate::{handlers, state::AppState};
use axum::{routing::get, Router};

pub fn router() -> Router<AppState> {
    Router::new().route("/api/menus/me", get(handlers::menu::my_menu))
}
