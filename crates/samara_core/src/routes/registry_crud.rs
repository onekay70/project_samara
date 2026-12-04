use axum::{Router, routing::get};

use crate::{handlers, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/registry/:kod", get(handlers::registry_crud::page))
        .route(
            "/registry/:kod/cetak",
            get(handlers::registry_crud::print_page),
        )
        .route(
            "/registry/:kod/surat/:id",
            get(handlers::registry_crud::letter_page),
        )
        .route(
            "/api/registry/:kod/surat/:id/verify",
            get(handlers::registry_crud::letter_verify),
        )
        .route(
            "/api/registry/:kod/meta",
            get(handlers::registry_crud::meta),
        )
        .route(
            "/api/registry/:kod/export.csv",
            get(handlers::registry_crud::export_csv),
        )
        .route(
            "/api/registry/:kod/retention",
            get(handlers::registry_crud::retention_preview)
                .post(handlers::registry_crud::retention_purge),
        )
        .route(
            "/api/registry/:kod/upload",
            axum::routing::post(handlers::registry_crud::upload_file),
        )
        .route(
            "/api/registry/:kod/fail/:nama",
            get(handlers::registry_crud::download_file),
        )
        .route(
            "/api/registry/:kod",
            get(handlers::registry_crud::list).post(handlers::registry_crud::create),
        )
        .route(
            "/api/registry/:kod/:id",
            get(handlers::registry_crud::get_one)
                .patch(handlers::registry_crud::update)
                .delete(handlers::registry_crud::soft_delete),
        )
}
