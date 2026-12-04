use axum::{routing::get, Router};

use crate::{handlers, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/registry/:kod", get(handlers::registry_crud::page))
        .route(
            "/registry/:kod/cetak",
            get(handlers::registry_crud::print_page),
        )
        .route(
            "/api/registry/:kod/meta",
            get(handlers::registry_crud::meta),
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
