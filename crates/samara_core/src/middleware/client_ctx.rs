use std::net::SocketAddr;

use async_trait::async_trait;
use axum::{
    extract::{ConnectInfo, FromRequestParts},
    http::{header, request::Parts},
};

use crate::{
    error::AppError,
    middleware::{rate_limit::client_ip, AuthUser},
    services::log_audit,
    state::AppState,
};

/// Konteks klien (IP sebenar + User-Agent) untuk tujuan audit.
#[derive(Debug, Clone)]
pub struct ClientCtx {
    pub ip: String,
    pub ua: Option<String>,
}

#[async_trait]
impl FromRequestParts<AppState> for ClientCtx {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let addr = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|c| c.0)
            .ok_or_else(|| AppError::Internal("ConnectInfo tiada".into()))?;

        let ip = client_ip(&parts.headers, &addr, state.trust_proxy).to_string();
        let ua = parts
            .headers
            .get(header::USER_AGENT)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.chars().take(300).collect::<String>());

        Ok(ClientCtx { ip, ua })
    }
}

/// Rekod tindakan admin ke `audit_trails`.
pub async fn audit_admin(
    state: &AppState,
    me: &AuthUser,
    ctx: &ClientCtx,
    action: &str,
    module: &str,
    entity: &str,
    detail: &str,
) {
    log_audit(
        &state.db,
        Some(me.id),
        Some(&me.nama_penuh),
        action,
        module,
        Some(entity),
        Some(detail),
        Some(&ctx.ip),
        ctx.ua.as_deref(),
    )
    .await;
}
