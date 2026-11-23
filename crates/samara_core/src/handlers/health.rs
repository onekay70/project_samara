//! Kesihatan enjin — tanpa autentikasi (untuk probe deploy).

use axum::{extract::State, http::StatusCode, Json};
use serde_json::{json, Value};

use crate::{state::AppState, ENGINE_VERSION};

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
