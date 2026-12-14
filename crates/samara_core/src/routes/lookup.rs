use crate::{handlers, state::AppState};
use axum::{
    routing::{get, patch},
    Router,
};

pub fn router() -> Router<AppState> {
    Router::new()
        // PUBLIC CASCADING
        .route("/api/lookup/negeri", get(handlers::lookup::public_negeri))
        .route(
            "/api/lookup/bandar/:negeri_kod",
            get(handlers::lookup::public_bandar),
        )
        .route(
            "/api/lookup/daerah/:bandar_kod",
            get(handlers::lookup::public_daerah),
        )
        .route(
            "/api/lookup/mukim/:daerah_kod",
            get(handlers::lookup::public_mukim),
        )
        .route(
            "/api/lookup/poskod/:bandar_kod",
            get(handlers::lookup::public_poskod),
        )
        // ADMIN PAGES
        .route("/admin/lookup", get(handlers::lookup::page_root))
        .route("/admin/lookup/:jenis", get(handlers::lookup::page))
        // ADMIN API — NEGERI
        .route(
            "/api/admin/lookup/negeri",
            get(handlers::lookup::admin_list_negeri).post(handlers::lookup::admin_create_negeri),
        )
        .route(
            "/api/admin/lookup/negeri/:kod",
            patch(handlers::lookup::admin_update_negeri)
                .delete(handlers::lookup::admin_delete_negeri),
        )
        // ADMIN API — BANDAR
        .route(
            "/api/admin/lookup/bandar",
            get(handlers::lookup::admin_list_bandar).post(handlers::lookup::admin_create_bandar),
        )
        .route(
            "/api/admin/lookup/bandar/:kod",
            patch(handlers::lookup::admin_update_bandar)
                .delete(handlers::lookup::admin_delete_bandar),
        )
        // ADMIN API — DAERAH
        .route(
            "/api/admin/lookup/daerah",
            get(handlers::lookup::admin_list_daerah).post(handlers::lookup::admin_create_daerah),
        )
        .route(
            "/api/admin/lookup/daerah/:kod",
            patch(handlers::lookup::admin_update_daerah)
                .delete(handlers::lookup::admin_delete_daerah),
        )
        // ADMIN API — MUKIM
        .route(
            "/api/admin/lookup/mukim",
            get(handlers::lookup::admin_list_mukim).post(handlers::lookup::admin_create_mukim),
        )
        .route(
            "/api/admin/lookup/mukim/:kod",
            patch(handlers::lookup::admin_update_mukim)
                .delete(handlers::lookup::admin_delete_mukim),
        )
        // ADMIN API — POSKOD
        .route(
            "/api/admin/lookup/poskod",
            get(handlers::lookup::admin_list_poskod).post(handlers::lookup::admin_create_poskod),
        )
        .route(
            "/api/admin/lookup/poskod/:kod",
            patch(handlers::lookup::admin_update_poskod)
                .delete(handlers::lookup::admin_delete_poskod),
        )
}
