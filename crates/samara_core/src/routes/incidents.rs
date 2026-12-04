use axum::{routing::get, Router};

use crate::{handlers, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/insiden", get(handlers::incidents::page))
        .route(
            "/api/admin/incidents",
            get(handlers::incidents::list).post(handlers::incidents::create),
        )
        .route(
            "/api/admin/incidents/:id",
            get(handlers::incidents::get_one).patch(handlers::incidents::update),
        )
}
