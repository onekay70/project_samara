use axum::{
    extract::{Query, State},
    response::Html,
    Json,
};
use serde::Deserialize;

use crate::{
    app::html_page,
    error::AppError,
    middleware::{AdminPage, AdminUser},
    models::{perms, AuditTrailView, MailLogView, PagedAudit, PagedMail},
    state::AppState,
};

// ---- Halaman HTML ----
pub async fn audit_page(
    State(s): State<AppState>,
    AdminPage(_): AdminPage,
) -> Html<String> {
    html_page(include_str!("../../templates/audit.html"), &s.app_name)
}

// ---- GET /api/admin/audit ----
fn d_page() -> i64 { 1 }
fn d_pp()   -> i64 { 5 }     // ← 15 → 5

#[derive(Debug, Deserialize)]
pub struct AuditQuery {
    #[serde(default = "d_page")] pub page:     i64,
    #[serde(default = "d_pp")]   pub per_page: i64,
    pub module: Option<String>,
    pub action: Option<String>,
    pub q:      Option<String>,
}

pub async fn list_audit(
    State(state): State<AppState>,
    AdminUser(u): AdminUser,
    Query(q): Query<AuditQuery>,
) -> Result<Json<PagedAudit>, AppError> {
    u.require(perms::AUDIT_LIHAT)?;
    let page     = q.page.max(1);
    let per_page = q.per_page.clamp(1, 50);   // ← 100 → 50
    let offset   = (page - 1) * per_page;

    let module = q.module.as_deref().filter(|s| !s.is_empty());
    let action = q.action.as_deref().filter(|s| !s.is_empty());
    let search = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());

    let (total,): (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*) FROM audit_trails
           WHERE ($1::text IS NULL OR module = $1)
             AND ($2::text IS NULL OR action = $2)
             AND ($3::text IS NULL OR user_emel ILIKE '%'||$3||'%'
                                  OR detail    ILIKE '%'||$3||'%')"#,
    )
    .bind(module).bind(action).bind(search)
    .fetch_one(&state.db).await?;

    let data: Vec<AuditTrailView> = sqlx::query_as(
        r#"SELECT id, user_id, user_emel, action, module, entity, detail, ip_address, created_at
           FROM audit_trails
           WHERE ($1::text IS NULL OR module = $1)
             AND ($2::text IS NULL OR action = $2)
             AND ($3::text IS NULL OR user_emel ILIKE '%'||$3||'%'
                                  OR detail    ILIKE '%'||$3||'%')
           ORDER BY created_at DESC
           LIMIT $4 OFFSET $5"#,
    )
    .bind(module).bind(action).bind(search).bind(per_page).bind(offset)
    .fetch_all(&state.db).await?;

    let total_pages = ((total as f64) / (per_page as f64)).ceil() as i64;
    Ok(Json(PagedAudit { data, total, page, per_page, total_pages }))
}

// ---- GET /api/admin/mail-logs ----
#[derive(Debug, Deserialize)]
pub struct MailQuery {
    #[serde(default = "d_page")] pub page:     i64,
    #[serde(default = "d_pp")]   pub per_page: i64,
    pub status: Option<String>,
    pub q:      Option<String>,
}

pub async fn list_mail_logs(
    State(state): State<AppState>,
    AdminUser(u): AdminUser,
    Query(q): Query<MailQuery>,
) -> Result<Json<PagedMail>, AppError> {
    u.require(perms::AUDIT_LIHAT)?;
    let page     = q.page.max(1);
    let per_page = q.per_page.clamp(1, 100);
    let offset   = (page - 1) * per_page;

    let status = q.status.as_deref().filter(|s| !s.is_empty());
    let search = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());

    let (total,): (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*) FROM mail_logs
           WHERE ($1::text IS NULL OR status = $1)
             AND ($2::text IS NULL OR recipient ILIKE '%'||$2||'%'
                                  OR subject   ILIKE '%'||$2||'%')"#,
    )
    .bind(status).bind(search).fetch_one(&state.db).await?;

    let data: Vec<MailLogView> = sqlx::query_as(
        r#"SELECT id, recipient, subject, status, error, created_at, sent_at
           FROM mail_logs
           WHERE ($1::text IS NULL OR status = $1)
             AND ($2::text IS NULL OR recipient ILIKE '%'||$2||'%'
                                  OR subject   ILIKE '%'||$2||'%')
           ORDER BY created_at DESC
           LIMIT $3 OFFSET $4"#,
    )
    .bind(status).bind(search).bind(per_page).bind(offset)
    .fetch_all(&state.db).await?;

    let total_pages = ((total as f64) / (per_page as f64)).ceil() as i64;
    Ok(Json(PagedMail { data, total, page, per_page, total_pages }))
}