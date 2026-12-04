use axum::{
    routing::{get, post},
    Router,
};

use crate::{handlers, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/emel", get(handlers::mail_settings::page))
        .route(
            "/api/admin/mail/settings",
            get(handlers::mail_settings::settings),
        )
        .route(
            "/api/admin/mail/test",
            post(handlers::mail_settings::test_send),
        )
}
