use crate::{handlers, state::AppState};
use axum::{
    routing::{get, patch},
    Router,
};

pub fn router() -> Router<AppState> {
    Router::new()
        // Public
        .route(
            "/api/announcements/active",
            get(handlers::announcement::active_list),
        )
        // Admin
        .route(
            "/admin/pengumuman",
            get(handlers::announcement::pengumuman_page),
        )
        .route(
            "/api/admin/announcements",
            get(handlers::announcement::list_announcements)
                .post(handlers::announcement::create_announcement),
        )
        .route(
            "/api/admin/announcements/:id",
            patch(handlers::announcement::update_announcement)
                .delete(handlers::announcement::delete_announcement),
        )
}
