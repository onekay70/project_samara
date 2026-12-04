//! Tetapan emel (env-backed) + ujian hantar untuk Super Admin.

use axum::extract::State;
use axum::{response::Html, Json};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    app::html_page,
    error::AppError,
    middleware::{audit_admin, ClientCtx, SuperAdmin, SuperAdminPage},
    services::MailJob,
    state::AppState,
};

const PAGE: &str = include_str!("../../templates/mail_settings.html");

fn mask(s: &str) -> String {
    let t = s.trim();
    if t.len() <= 4 {
        return "****".into();
    }
    format!("{}…{}", &t[..2], &t[t.len().saturating_sub(2)..])
}

/// GET /admin/emel — halaman status SMTP (tanpa dedah password).
pub async fn page(State(s): State<AppState>, SuperAdminPage(_): SuperAdminPage) -> Html<String> {
    html_page(PAGE, &s.app_name)
}

/// GET /api/admin/mail/settings
pub async fn settings(
    State(_s): State<AppState>,
    SuperAdmin(_): SuperAdmin,
) -> Result<Json<Value>, AppError> {
    let host = std::env::var("SMTP_HOST")
        .ok()
        .filter(|h| !h.trim().is_empty());
    let port = std::env::var("SMTP_PORT").unwrap_or_else(|_| "587".into());
    let user = std::env::var("SMTP_USER")
        .ok()
        .filter(|u| !u.trim().is_empty());
    let pass_set = std::env::var("SMTP_PASS")
        .ok()
        .filter(|p| !p.trim().is_empty())
        .is_some();
    let from = std::env::var("SMTP_FROM").ok();
    let configured = host.is_some() && user.is_some() && pass_set;
    Ok(Json(json!({
        "configured": configured,
        "dev_mode": !configured,
        "smtp_host": host,
        "smtp_port": port,
        "smtp_user": user.as_deref().map(mask),
        "smtp_pass_set": pass_set,
        "smtp_from": from,
        "nota": "Konfigurasi dibaca dari .env — kemaskini fail persekitaran dan restart untuk ubah SMTP.",
    })))
}

#[derive(Debug, Deserialize)]
pub struct TestMailBody {
    pub recipient: String,
}

/// POST /api/admin/mail/test — queue emel ujian (bukan sensitif).
pub async fn test_send(
    State(s): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Json(p): Json<TestMailBody>,
) -> Result<Json<Value>, AppError> {
    let to = p.recipient.trim().to_lowercase();
    if !to.contains('@') || to.len() < 5 {
        return Err(AppError::BadRequest("Emel penerima tidak sah.".into()));
    }
    let subject = format!("[{}] Ujian emel SAMARA", s.app_name);
    let body = format!(
        "<p>Ini ialah emel ujian dari <strong>{}</strong>.</p><p>Jika anda menerima ini, SMTP berfungsi.</p>",
        html_escape_basic(&s.app_name)
    );
    s.mailer
        .send(MailJob {
            recipient: to.clone(),
            subject: subject.clone(),
            body_html: body,
            sensitive: false,
        })
        .await
        .map_err(AppError::Internal)?;

    audit_admin(
        &s,
        &me,
        &ctx,
        "CREATE",
        "SYSTEM",
        "mail/test",
        &format!("Ujian emel ke {to}"),
    )
    .await;

    Ok(Json(json!({
        "status": "ok",
        "mesej": "Emel ujian telah diqueue. Semak peti masuk / mail_logs.",
        "recipient": to,
    })))
}

fn html_escape_basic(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
