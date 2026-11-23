use axum::{routing::get, Router};
use crate::{handlers, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/audit",         get(handlers::audit::audit_page))
        .route("/api/admin/audit",     get(handlers::audit::list_audit))
        .route("/api/admin/mail-logs", get(handlers::audit::list_mail_logs))
}