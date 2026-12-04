use std::net::SocketAddr;

use axum::{
    extract::{ConnectInfo, Request, State},
    middleware::Next,
    response::Response,
};
use tower_sessions::Session;

use crate::{services::visitor, state::AppState};

/// Middleware global: rekod sesi pelawat (UPSERT + last_seen).
/// Hanya untuk laluan HTML awam — abaikan /static dan /api.
pub async fn track_visitor(
    State(state): State<AppState>,
    session: Session,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    state.metrics.inc_http();
    let path = req.uri().path().to_string();

    // Abaikan aset statik & API (jimat DB write)
    if !path.starts_with("/static") && !path.starts_with("/api/") && !path.contains('.') {
        // Ambil atau cipta session_key
        let key: String = match session.get::<String>("visitor_key").await.ok().flatten() {
            Some(k) => k,
            None => {
                let k = visitor::new_session_key();
                let _ = session.insert("visitor_key", &k).await;
                k
            }
        };

        let ip = addr.ip().to_string();
        let ua = req
            .headers()
            .get(axum::http::header::USER_AGENT)
            .and_then(|v| v.to_str().ok());

        visitor::touch(&state.db, &key, Some(&ip), ua).await;
    }

    next.run(req).await
}
