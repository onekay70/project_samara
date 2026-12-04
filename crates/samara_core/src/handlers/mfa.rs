//! TOTP MFA setup untuk Super Admin.

use axum::extract::State;
use axum::response::Html;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;

use crate::{
    app::html_page,
    error::AppError,
    middleware::{audit_admin, ClientCtx, SuperAdmin, SuperAdminPage},
    services::totp,
    state::AppState,
};

const PAGE: &str = include_str!("../../templates/mfa_settings.html");

/// GET /admin/mfa
pub async fn page(State(s): State<AppState>, SuperAdminPage(_): SuperAdminPage) -> Html<String> {
    html_page(PAGE, &s.app_name)
}

/// GET /api/auth/mfa/totp/status
pub async fn totp_status(
    State(s): State<AppState>,
    SuperAdmin(me): SuperAdmin,
) -> Result<Json<Value>, AppError> {
    let enabled: bool = sqlx::query_scalar("SELECT totp_enabled FROM users WHERE id = $1")
        .bind(me.id)
        .fetch_one(&s.db)
        .await?;
    Ok(Json(json!({ "totp_enabled": enabled })))
}

/// POST /api/auth/mfa/totp/setup — jana secret (belum aktif sehingga confirm).
pub async fn totp_setup(
    State(s): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
) -> Result<Json<Value>, AppError> {
    let emel: String = sqlx::query_scalar("SELECT emel FROM users WHERE id = $1")
        .bind(me.id)
        .fetch_one(&s.db)
        .await?;
    let (stored, base32, uri, qr_base64) =
        totp::generate_setup(&s.captcha_secret, &emel, &s.app_name)?;

    sqlx::query(
        "UPDATE users SET totp_secret = $2, totp_enabled = FALSE, updated_at = NOW() WHERE id = $1",
    )
    .bind(me.id)
    .bind(&stored)
    .execute(&s.db)
    .await?;

    audit_admin(
        &s,
        &me,
        &ctx,
        "UPDATE",
        "AUTH",
        &format!("users/{}/totp", me.id),
        "Jana secret TOTP MFA (belum diaktifkan)",
    )
    .await;

    Ok(Json(json!({
        "otpauth_url": uri,
        "secret": base32,
        "qr_base64": qr_base64,
        "mesej": "Imbas QR / masukkan secret, kemudian sahkan dengan kod 6 digit.",
    })))
}

#[derive(Debug, Deserialize)]
pub struct TotpConfirm {
    pub code: String,
}

/// POST /api/auth/mfa/totp/confirm — aktifkan selepas kod sah.
pub async fn totp_confirm(
    State(s): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Json(p): Json<TotpConfirm>,
) -> Result<Json<Value>, AppError> {
    let row = sqlx::query("SELECT totp_secret, totp_enabled FROM users WHERE id = $1")
        .bind(me.id)
        .fetch_one(&s.db)
        .await?;
    let secret: Option<String> = row.try_get("totp_secret")?;
    let enabled: bool = row.try_get("totp_enabled")?;
    let Some(stored) = secret else {
        return Err(AppError::BadRequest("Sila jana setup TOTP dahulu.".into()));
    };
    if enabled {
        return Err(AppError::BadRequest("MFA sudah aktif.".into()));
    }
    if !totp::verify_stored(&s.captcha_secret, &stored, p.code.trim()) {
        return Err(AppError::BadRequest("Kod TOTP tidak sah.".into()));
    }
    sqlx::query("UPDATE users SET totp_enabled = TRUE, updated_at = NOW() WHERE id = $1")
        .bind(me.id)
        .execute(&s.db)
        .await?;
    audit_admin(
        &s,
        &me,
        &ctx,
        "UPDATE",
        "AUTH",
        &format!("users/{}/totp", me.id),
        "Aktifkan TOTP MFA",
    )
    .await;
    Ok(Json(json!({ "status": "ok", "totp_enabled": true })))
}

#[derive(Debug, Deserialize)]
pub struct TotpDisable {
    pub code: String,
}

/// POST /api/auth/mfa/totp/disable — nyahaktif (perlukan kod semasa).
pub async fn totp_disable(
    State(s): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Json(p): Json<TotpDisable>,
) -> Result<Json<Value>, AppError> {
    let row = sqlx::query("SELECT totp_secret, totp_enabled FROM users WHERE id = $1")
        .bind(me.id)
        .fetch_one(&s.db)
        .await?;
    let secret: Option<String> = row.try_get("totp_secret")?;
    let enabled: bool = row.try_get("totp_enabled")?;
    if !enabled {
        return Ok(Json(json!({ "status": "ok", "totp_enabled": false })));
    }
    let Some(stored) = secret else {
        return Err(AppError::BadRequest("Secret MFA tiada.".into()));
    };
    if !totp::verify_stored(&s.captcha_secret, &stored, p.code.trim()) {
        return Err(AppError::BadRequest("Kod TOTP tidak sah.".into()));
    }
    sqlx::query(
        "UPDATE users SET totp_enabled = FALSE, totp_secret = NULL, updated_at = NOW() WHERE id = $1",
    )
    .bind(me.id)
    .execute(&s.db)
    .await?;
    audit_admin(
        &s,
        &me,
        &ctx,
        "UPDATE",
        "AUTH",
        &format!("users/{}/totp", me.id),
        "Nyahaktif TOTP MFA",
    )
    .await;
    Ok(Json(json!({ "status": "ok", "totp_enabled": false })))
}
