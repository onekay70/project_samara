use axum::{
    routing::{get, post},
    Router,
};

use crate::{handlers, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/module-wizard", get(handlers::module_wizard::page))
        .route(
            "/api/admin/module-wizard/presets",
            get(handlers::module_wizard::presets),
        )
        .route(
            "/api/admin/module-wizard/create-from-preset",
            post(handlers::module_wizard::create_from_preset),
        )
        .route(
            "/api/admin/module-wizard/preview",
            post(handlers::module_wizard::preview),
        )
        .route(
            "/api/admin/module-wizard/create",
            post(handlers::module_wizard::create),
        )
        .route(
            "/api/admin/module-wizard/:kod/checklist",
            get(handlers::module_wizard::checklist),
        )
}
