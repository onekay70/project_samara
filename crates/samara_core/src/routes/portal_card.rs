use crate::{handlers, state::AppState};
use axum::{
    routing::{get, patch},
    Router,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/portal-cards", get(handlers::portal_card::public_list))
        .route(
            "/admin/portal-cards",
            get(handlers::portal_card::admin_page),
        )
        .route(
            "/api/admin/portal-cards",
            get(handlers::portal_card::admin_list).post(handlers::portal_card::create_card),
        )
        .route(
            "/api/admin/portal-cards/:id",
            patch(handlers::portal_card::update_card).delete(handlers::portal_card::delete_card),
        )
}
