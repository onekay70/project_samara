use axum::{
    routing::{get, patch},
    Router,
};

use crate::{handlers, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/portal/settings",
            get(handlers::portal_settings::public_bundle),
        )
        .route(
            "/admin/portal-settings",
            get(handlers::portal_settings::admin_page),
        )
        .route(
            "/api/admin/portal-settings",
            get(handlers::portal_settings::admin_get_settings)
                .patch(handlers::portal_settings::admin_update_settings),
        )
        .route(
            "/api/admin/portal-social",
            get(handlers::portal_settings::admin_list_social)
                .post(handlers::portal_settings::admin_create_social),
        )
        .route(
            "/api/admin/portal-social/:id",
            patch(handlers::portal_settings::admin_update_social)
                .delete(handlers::portal_settings::admin_delete_social),
        )
}
