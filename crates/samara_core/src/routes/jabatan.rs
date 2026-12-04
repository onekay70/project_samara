use axum::{routing::get, Router};

use crate::{handlers, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/jabatan", get(handlers::jabatan::list_public))
        .route(
            "/api/admin/jabatan",
            get(handlers::jabatan::list_admin).post(handlers::jabatan::create),
        )
}
