use axum::{
    routing::get,
    Router,
};

use crate::{handlers, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        // Halaman HTML
        .route("/admin/dashboard",  get(handlers::admin::dashboard_page))
        .route("/admin/pengguna",   get(handlers::admin::pengguna_page))
        .route("/admin/dual-control", get(handlers::dual_control::page))

        // API — senarai & cipta
        .route(
            "/api/admin/pengguna",
            get(handlers::admin::list_pengguna)
                .post(handlers::admin::create_pengguna),
        )

        // API — detail / kemaskini / padam (method chaining)
        .route(
            "/api/admin/pengguna/:id",
            get(handlers::admin::get_pengguna)
                .patch(handlers::admin::update_pengguna)
                .delete(handlers::admin::delete_pengguna),
        )

        .route("/api/admin/roles", get(handlers::admin::list_roles))
        .route("/api/admin/metrics", get(handlers::health::metrics_admin))
        .route(
            "/api/admin/dual-control",
            get(handlers::dual_control::list_pending),
        )
        .route(
            "/api/admin/dual-control/:id/approve",
            axum::routing::post(handlers::dual_control::approve),
        )
        .route(
            "/api/admin/dual-control/:id/reject",
            axum::routing::post(handlers::dual_control::reject),
        )
        // Senarai ringkas peranan untuk UI (semua pengguna log masuk)
        .route("/api/roles",       get(handlers::admin::public_roles))
}