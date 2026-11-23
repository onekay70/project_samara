use axum::{
    routing::{get, patch},
    Router,
};
use crate::{handlers, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/menu", get(handlers::sys_menu::page))
        .route(
            "/api/admin/menus",
            get(handlers::sys_menu::list_menu)
                .post(handlers::sys_menu::create_menu),
        )
        .route(
            "/api/admin/menus/:id",
            patch(handlers::sys_menu::update_menu)
                .delete(handlers::sys_menu::delete_menu),
        )
}