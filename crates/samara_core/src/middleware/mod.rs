pub mod auth;
pub mod client_ctx;
pub mod csp;
pub mod enforce_pw_change;
pub mod origin_check;
pub mod rate_limit;
pub mod track_visitor;

pub use auth::*;
pub use client_ctx::{audit_admin, ClientCtx};
pub use csp::{csp_nonce_middleware, CspLayerConfig};
pub use enforce_pw_change::enforce_pw_change;
pub use track_visitor::track_visitor;

use crate::{error::AppError, state::AppState};
use axum::{
    extract::{ConnectInfo, Request, State},
    middleware::Next,
    response::Response,
};
use std::net::SocketAddr;

use rate_limit::client_ip;

/// Rate-limit untuk /api/auth/login (10 cubaan / 60s)
pub async fn login_rate_limit(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let ip = client_ip(req.headers(), &addr, state.trust_proxy);
    if !state
        .login_limiter
        .check_shared(&state.db, "login", &ip.to_string())
        .await?
    {
        tracing::warn!("Login rate-limit exceeded untuk IP {ip}");
        return Err(AppError::TooManyRequests);
    }
    Ok(next.run(req).await)
}

/// Rate-limit untuk /api/auth/register (5 cubaan / 60s — lebih ketat)
pub async fn daftar_rate_limit(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let ip = client_ip(req.headers(), &addr, state.trust_proxy);
    if !state
        .daftar_limiter
        .check_shared(&state.db, "register", &ip.to_string())
        .await?
    {
        tracing::warn!("Daftar rate-limit exceeded untuk IP {ip}");
        return Err(AppError::TooManyRequests);
    }
    Ok(next.run(req).await)
}

/// Rate-limit untuk /api/auth/forgot-password (5 / 10 minit per IP)
pub async fn forgot_rate_limit(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let ip = client_ip(req.headers(), &addr, state.trust_proxy);
    if !state
        .forgot_limiter
        .check_shared(&state.db, "forgot-ip", &ip.to_string())
        .await?
    {
        tracing::warn!("Forgot-password rate-limit exceeded untuk IP {ip}");
        return Err(AppError::TooManyRequests);
    }
    Ok(next.run(req).await)
}

/// Rate-limit untuk /api/auth/change-password (5 / 10 minit per IP)
pub async fn change_pw_rate_limit(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let ip = client_ip(req.headers(), &addr, state.trust_proxy);
    if !state
        .change_pw_limiter
        .check_shared(&state.db, "change-password", &ip.to_string())
        .await?
    {
        tracing::warn!("Change-password rate-limit exceeded untuk IP {ip}");
        return Err(AppError::TooManyRequests);
    }
    Ok(next.run(req).await)
}

/// Rate-limit untuk GET /api/auth/captcha (30 / 60s per IP)
pub async fn captcha_rate_limit(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let ip = client_ip(req.headers(), &addr, state.trust_proxy);
    if !state
        .captcha_limiter
        .check_shared(&state.db, "captcha", &ip.to_string())
        .await?
    {
        tracing::warn!("CAPTCHA rate-limit exceeded untuk IP {ip}");
        return Err(AppError::TooManyRequests);
    }
    Ok(next.run(req).await)
}
