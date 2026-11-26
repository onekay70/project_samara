use axum::{routing::get, Router};

use crate::{handlers, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/halaman/:slug", get(handlers::cms_page::public_page))
        .route("/api/halaman/:slug", get(handlers::cms_page::public_json))
        .route("/admin/halaman", get(handlers::cms_page::admin_page))
        .route(
            "/api/admin/halaman",
            get(handlers::cms_page::admin_list).post(handlers::cms_page::admin_create),
        )
        .route(
            "/api/admin/halaman/:id",
            get(handlers::cms_page::admin_get)
                .patch(handlers::cms_page::admin_update)
                .delete(handlers::cms_page::admin_delete),
        )
}
