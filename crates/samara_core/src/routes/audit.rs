use axum::{
    routing::{get, post},
    Router,
};
use crate::{handlers, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/audit", get(handlers::audit::audit_page))
        .route("/api/admin/audit", get(handlers::audit::list_audit))
        .route("/api/admin/audit/export.csv", get(handlers::audit::export_audit_csv))
        .route("/api/admin/audit/ringkas", get(handlers::audit::ringkas))
        .route("/api/admin/audit/purge", post(handlers::audit::purge))
        .route("/api/admin/mail-logs", get(handlers::audit::list_mail_logs))
        .route("/api/admin/mail-logs/export.csv", get(handlers::audit::export_mail_csv))
}
