//! Kesihatan enjin — tanpa autentikasi (untuk probe deploy).

use axum::{
    extract::State,
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};

use crate::{middleware::auth::AdminUser, state::AppState, ENGINE_VERSION};

/// GET /health — liveness (proses hidup).
pub async fn liveness() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "engine": ENGINE_VERSION,
    }))
}

/// GET /health/ready — readiness (DB boleh dihubungi).
pub async fn readiness(State(s): State<AppState>) -> Result<Json<Value>, StatusCode> {
    sqlx::query("SELECT 1")
        .execute(&s.db)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok(Json(json!({
        "status": "ready",
        "engine": ENGINE_VERSION,
        "database": "ok",
    })))
}

fn prometheus_response(s: &AppState) -> Response {
    let body = s.metrics.render_prometheus(ENGINE_VERSION);
    (
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        body,
    )
        .into_response()
}

/// GET /metrics — Prometheus text (hanya jika `METRICS_PUBLIC=true`).
pub async fn metrics_public(State(s): State<AppState>) -> Result<Response, StatusCode> {
    if !s.metrics_public {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(prometheus_response(&s))
}

/// GET /api/admin/metrics — Prometheus untuk Admin / Super.
pub async fn metrics_admin(State(s): State<AppState>, _admin: AdminUser) -> Response {
    let _ = _admin;
    prometheus_response(&s)
}
