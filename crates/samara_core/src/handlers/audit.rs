//! Audit trail + mail logs — senarai, ringkas, eksport CSV, penahanan.

use axum::{
    extract::{Query, State},
    http::{header, HeaderMap},
    response::{Html, IntoResponse, Response},
    Json,
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    app::html_page,
    error::AppError,
    middleware::{audit_admin, AdminPage, AdminUser, ClientCtx, SuperAdmin},
    models::{perms, AuditTrailView, MailLogView, PagedAudit, PagedMail},
    services::csv::safe_cell as csv_cell,
    state::AppState,
};

// ---- Halaman HTML ----
pub async fn audit_page(State(s): State<AppState>, AdminPage(_): AdminPage) -> Html<String> {
    html_page(include_str!("../../templates/audit.html"), &s.app_name)
}

fn d_page() -> i64 {
    1
}
fn d_pp() -> i64 {
    10
}

fn csv_response(filename: &str, body: String) -> Response {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        "text/csv; charset=utf-8".parse().unwrap(),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        format!("attachment; filename=\"{filename}\"")
            .parse()
            .unwrap(),
    );
    (headers, body).into_response()
}

// ---- GET /api/admin/audit ----
#[derive(Debug, Deserialize)]
pub struct AuditQuery {
    #[serde(default = "d_page")]
    pub page: i64,
    #[serde(default = "d_pp")]
    pub per_page: i64,
    pub module: Option<String>,
    pub action: Option<String>,
    pub q: Option<String>,
    /// Tarikh mula inklusif (YYYY-MM-DD, UTC).
    pub from: Option<String>,
    /// Tarikh akhir inklusif (YYYY-MM-DD, UTC).
    pub to: Option<String>,
}

fn parse_day(label: &str, raw: Option<&str>) -> Result<Option<NaiveDate>, AppError> {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map(Some).map_err(|_| {
        AppError::BadRequest(format!("{label} mesti YYYY-MM-DD"))
    })
}

fn day_start(d: NaiveDate) -> DateTime<Utc> {
    DateTime::<Utc>::from_naive_utc_and_offset(d.and_hms_opt(0, 0, 0).unwrap(), Utc)
}

fn day_end_exclusive(d: NaiveDate) -> DateTime<Utc> {
    day_start(d.succ_opt().unwrap_or(d))
}

pub async fn list_audit(
    State(state): State<AppState>,
    AdminUser(u): AdminUser,
    Query(q): Query<AuditQuery>,
) -> Result<Json<PagedAudit>, AppError> {
    u.require(perms::AUDIT_LIHAT)?;
    let page = q.page.max(1);
    let per_page = q.per_page.clamp(1, 50);
    let offset = (page - 1) * per_page;

    let module = q.module.as_deref().filter(|s| !s.is_empty());
    let action = q.action.as_deref().filter(|s| !s.is_empty());
    let search = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let from_d = parse_day("from", q.from.as_deref())?;
    let to_d = parse_day("to", q.to.as_deref())?;
    if let (Some(a), Some(b)) = (from_d, to_d) {
        if a > b {
            return Err(AppError::BadRequest(
                "from tidak boleh selepas to".into(),
            ));
        }
    }
    let from_ts = from_d.map(day_start);
    let to_ts = to_d.map(day_end_exclusive);

    let (total,): (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*) FROM audit_trails
           WHERE ($1::text IS NULL OR module = $1)
             AND ($2::text IS NULL OR action = $2)
             AND ($3::text IS NULL OR user_emel ILIKE '%'||$3||'%'
                                  OR detail    ILIKE '%'||$3||'%'
                                  OR COALESCE(entity,'') ILIKE '%'||$3||'%')
             AND ($4::timestamptz IS NULL OR created_at >= $4)
             AND ($5::timestamptz IS NULL OR created_at < $5)"#,
    )
    .bind(module)
    .bind(action)
    .bind(search)
    .bind(from_ts)
    .bind(to_ts)
    .fetch_one(&state.db)
    .await?;

    let data: Vec<AuditTrailView> = sqlx::query_as(
        r#"SELECT id, user_id, user_emel, action, module, entity, detail, ip_address, created_at
           FROM audit_trails
           WHERE ($1::text IS NULL OR module = $1)
             AND ($2::text IS NULL OR action = $2)
             AND ($3::text IS NULL OR user_emel ILIKE '%'||$3||'%'
                                  OR detail    ILIKE '%'||$3||'%'
                                  OR COALESCE(entity,'') ILIKE '%'||$3||'%')
             AND ($4::timestamptz IS NULL OR created_at >= $4)
             AND ($5::timestamptz IS NULL OR created_at < $5)
           ORDER BY created_at DESC
           LIMIT $6 OFFSET $7"#,
    )
    .bind(module)
    .bind(action)
    .bind(search)
    .bind(from_ts)
    .bind(to_ts)
    .bind(per_page)
    .bind(offset)
    .fetch_all(&state.db)
    .await?;

    let total_pages = ((total as f64) / (per_page as f64)).ceil() as i64;
    Ok(Json(PagedAudit {
        data,
        total,
        page,
        per_page,
        total_pages,
    }))
}

/// GET /api/admin/audit/export.csv
pub async fn export_audit_csv(
    State(state): State<AppState>,
    AdminUser(u): AdminUser,
    Query(q): Query<AuditQuery>,
) -> Result<Response, AppError> {
    u.require(perms::AUDIT_LIHAT)?;
    let module = q.module.as_deref().filter(|s| !s.is_empty());
    let action = q.action.as_deref().filter(|s| !s.is_empty());
    let search = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let from_d = parse_day("from", q.from.as_deref())?;
    let to_d = parse_day("to", q.to.as_deref())?;
    if let (Some(a), Some(b)) = (from_d, to_d) {
        if a > b {
            return Err(AppError::BadRequest(
                "from tidak boleh selepas to".into(),
            ));
        }
    }
    let from_ts = from_d.map(day_start);
    let to_ts = to_d.map(day_end_exclusive);

    let data: Vec<AuditTrailView> = sqlx::query_as(
        r#"SELECT id, user_id, user_emel, action, module, entity, detail, ip_address, created_at
           FROM audit_trails
           WHERE ($1::text IS NULL OR module = $1)
             AND ($2::text IS NULL OR action = $2)
             AND ($3::text IS NULL OR user_emel ILIKE '%'||$3||'%'
                                  OR detail    ILIKE '%'||$3||'%'
                                  OR COALESCE(entity,'') ILIKE '%'||$3||'%')
             AND ($4::timestamptz IS NULL OR created_at >= $4)
             AND ($5::timestamptz IS NULL OR created_at < $5)
           ORDER BY created_at DESC
           LIMIT 10000"#,
    )
    .bind(module)
    .bind(action)
    .bind(search)
    .bind(from_ts)
    .bind(to_ts)
    .fetch_all(&state.db)
    .await?;

    let mut out = String::from("id,created_at,module,action,user_emel,entity,detail,ip_address\n");
    for r in &data {
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{}\n",
            r.id,
            r.created_at.to_rfc3339(),
            csv_cell(&r.module),
            csv_cell(&r.action),
            csv_cell(r.user_emel.as_deref().unwrap_or("")),
            csv_cell(r.entity.as_deref().unwrap_or("")),
            csv_cell(r.detail.as_deref().unwrap_or("")),
            csv_cell(r.ip_address.as_deref().unwrap_or("")),
        ));
    }
    Ok(csv_response("audit_trails.csv", out))
}

// ---- GET /api/admin/mail-logs ----
#[derive(Debug, Deserialize)]
pub struct MailQuery {
    #[serde(default = "d_page")]
    pub page: i64,
    #[serde(default = "d_pp")]
    pub per_page: i64,
    pub status: Option<String>,
    pub q: Option<String>,
}

pub async fn list_mail_logs(
    State(state): State<AppState>,
    AdminUser(u): AdminUser,
    Query(q): Query<MailQuery>,
) -> Result<Json<PagedMail>, AppError> {
    u.require(perms::AUDIT_LIHAT)?;
    let page = q.page.max(1);
    let per_page = q.per_page.clamp(1, 100);
    let offset = (page - 1) * per_page;

    let status = q.status.as_deref().filter(|s| !s.is_empty());
    let search = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());

    let (total,): (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*) FROM mail_logs
           WHERE ($1::text IS NULL OR status = $1)
             AND ($2::text IS NULL OR recipient ILIKE '%'||$2||'%'
                                  OR subject   ILIKE '%'||$2||'%'
                                  OR COALESCE(error,'') ILIKE '%'||$2||'%')"#,
    )
    .bind(status)
    .bind(search)
    .fetch_one(&state.db)
    .await?;

    let data: Vec<MailLogView> = sqlx::query_as(
        r#"SELECT id, recipient, subject, status, error, created_at, sent_at
           FROM mail_logs
           WHERE ($1::text IS NULL OR status = $1)
             AND ($2::text IS NULL OR recipient ILIKE '%'||$2||'%'
                                  OR subject   ILIKE '%'||$2||'%'
                                  OR COALESCE(error,'') ILIKE '%'||$2||'%')
           ORDER BY created_at DESC
           LIMIT $3 OFFSET $4"#,
    )
    .bind(status)
    .bind(search)
    .bind(per_page)
    .bind(offset)
    .fetch_all(&state.db)
    .await?;

    let total_pages = ((total as f64) / (per_page as f64)).ceil() as i64;
    Ok(Json(PagedMail {
        data,
        total,
        page,
        per_page,
        total_pages,
    }))
}

/// GET /api/admin/mail-logs/export.csv
pub async fn export_mail_csv(
    State(state): State<AppState>,
    AdminUser(u): AdminUser,
    Query(q): Query<MailQuery>,
) -> Result<Response, AppError> {
    u.require(perms::AUDIT_LIHAT)?;
    let status = q.status.as_deref().filter(|s| !s.is_empty());
    let search = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());

    let data: Vec<MailLogView> = sqlx::query_as(
        r#"SELECT id, recipient, subject, status, error, created_at, sent_at
           FROM mail_logs
           WHERE ($1::text IS NULL OR status = $1)
             AND ($2::text IS NULL OR recipient ILIKE '%'||$2||'%'
                                  OR subject   ILIKE '%'||$2||'%'
                                  OR COALESCE(error,'') ILIKE '%'||$2||'%')
           ORDER BY created_at DESC
           LIMIT 10000"#,
    )
    .bind(status)
    .bind(search)
    .fetch_all(&state.db)
    .await?;

    let mut out = String::from("created_at,recipient,subject,status,error,sent_at\n");
    for r in &data {
        out.push_str(&format!(
            "{},{},{},{},{},{}\n",
            r.created_at.to_rfc3339(),
            csv_cell(&r.recipient),
            csv_cell(&r.subject),
            csv_cell(&r.status),
            csv_cell(r.error.as_deref().unwrap_or("")),
            r.sent_at.map(|t| t.to_rfc3339()).unwrap_or_default(),
        ));
    }
    Ok(csv_response("mail_logs.csv", out))
}

/// GET /api/admin/audit/ringkas — kad ringkas 24j.
pub async fn ringkas(
    State(state): State<AppState>,
    AdminUser(u): AdminUser,
) -> Result<Json<Value>, AppError> {
    u.require(perms::AUDIT_LIHAT)?;

    let (audit_24h,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM audit_trails WHERE created_at >= NOW() - INTERVAL '24 hours'",
    )
    .fetch_one(&state.db)
    .await?;

    let (login_failed_24h,): (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*) FROM audit_trails
           WHERE action = 'LOGIN_FAILED'
             AND created_at >= NOW() - INTERVAL '24 hours'"#,
    )
    .fetch_one(&state.db)
    .await?;

    let (mail_failed_24h,): (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*) FROM mail_logs
           WHERE status = 'FAILED'
             AND created_at >= NOW() - INTERVAL '24 hours'"#,
    )
    .fetch_one(&state.db)
    .await?;

    let (mail_pending,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM mail_logs WHERE status = 'PENDING'")
            .fetch_one(&state.db)
            .await?;

    Ok(Json(json!({
        "audit_24h": audit_24h,
        "login_failed_24h": login_failed_24h,
        "mail_failed_24h": mail_failed_24h,
        "mail_pending": mail_pending,
    })))
}

#[derive(Debug, Deserialize)]
pub struct PurgePayload {
    /// Umur minimum (hari). Minimum 30.
    pub days: i64,
    /// `audit` | `mail` | `both`
    #[serde(default = "default_target")]
    pub target: String,
    /// Mesti tepat `PURGE` untuk elak klik tidak sengaja.
    #[serde(default)]
    pub confirm: String,
}
fn default_target() -> String {
    "both".into()
}

/// Laksana penahanan (dipanggil terus atau selepas dual-control approve).
pub async fn execute_purge_from_payload(
    state: &AppState,
    me: &crate::middleware::auth::AuthUser,
    ctx: &ClientCtx,
    payload: &Value,
) -> Result<Value, AppError> {
    me.require(perms::AUDIT_LIHAT)?;
    let days = payload
        .get("days")
        .and_then(|v| v.as_i64())
        .unwrap_or(30)
        .max(30);
    let target = payload
        .get("target")
        .and_then(|v| v.as_str())
        .unwrap_or("both")
        .trim()
        .to_ascii_lowercase();
    if !matches!(target.as_str(), "audit" | "mail" | "both") {
        return Err(AppError::BadRequest(
            "target mestilah audit, mail, atau both.".into(),
        ));
    }

    let mut audit_deleted: u64 = 0;
    let mut mail_deleted: u64 = 0;

    if target == "audit" || target == "both" {
        audit_deleted = sqlx::query(
            "DELETE FROM audit_trails WHERE created_at < NOW() - ($1::text || ' days')::interval",
        )
        .bind(days.to_string())
        .execute(&state.db)
        .await?
        .rows_affected();
    }
    if target == "mail" || target == "both" {
        mail_deleted = sqlx::query(
            "DELETE FROM mail_logs WHERE created_at < NOW() - ($1::text || ' days')::interval",
        )
        .bind(days.to_string())
        .execute(&state.db)
        .await?
        .rows_affected();
    }

    audit_admin(
        state,
        me,
        ctx,
        "DELETE",
        "SYSTEM",
        "audit/purge",
        &format!("Penahanan {days} hari ({target}): audit={audit_deleted}, mail={mail_deleted}"),
    )
    .await;

    Ok(json!({
        "status": "ok",
        "days": days,
        "target": target,
        "audit_deleted": audit_deleted,
        "mail_deleted": mail_deleted,
    }))
}

/// POST /api/admin/audit/purge — penahanan (Super Admin).
/// Jika `dual_control` aktif → enqueue PENDING (Super lain approve).
pub async fn purge(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Json(p): Json<PurgePayload>,
) -> Result<Json<Value>, AppError> {
    me.require(perms::AUDIT_LIHAT)?;
    if p.confirm.trim() != "PURGE" {
        return Err(AppError::BadRequest(
            "Sahkan penahanan dengan menghantar confirm: \"PURGE\".".into(),
        ));
    }
    let days = p.days.max(30);
    let target = p.target.trim().to_ascii_lowercase();
    if !matches!(target.as_str(), "audit" | "mail" | "both") {
        return Err(AppError::BadRequest(
            "target mestilah audit, mail, atau both.".into(),
        ));
    }

    let payload = json!({ "days": days, "target": target });

    if state.dual_control {
        let id = crate::services::dual_control::enqueue(
            &state.db,
            crate::services::dual_control::ACTION_AUDIT_PURGE,
            payload,
            me.id,
        )
        .await?;
        crate::services::dual_control::notify_supers(
            &state,
            id,
            crate::services::dual_control::ACTION_AUDIT_PURGE,
            me.id,
        )
        .await;
        audit_admin(
            &state,
            &me,
            &ctx,
            "CREATE",
            "SYSTEM",
            "dual-control",
            &format!("audit.purge dimohon dual_id={id}"),
        )
        .await;
        return Ok(Json(crate::services::dual_control::pending_response(
            id,
            crate::services::dual_control::ACTION_AUDIT_PURGE,
        )));
    }

    let result = execute_purge_from_payload(&state, &me, &ctx, &payload).await?;
    Ok(Json(result))
}

/// GET /api/admin/retention — polisi penahanan automatik.
pub async fn retention_get(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
) -> Result<Json<Value>, AppError> {
    me.require(perms::AUDIT_LIHAT)?;
    let pol = crate::services::retention::load(&state.db).await?;
    Ok(Json(json!(pol)))
}

/// PATCH /api/admin/retention
pub async fn retention_update(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Json(p): Json<crate::services::retention::UpdateRetention>,
) -> Result<Json<Value>, AppError> {
    me.require(perms::AUDIT_LIHAT)?;
    let pol = crate::services::retention::update(&state.db, p).await?;
    audit_admin(
        &state,
        &me,
        &ctx,
        "UPDATE",
        "SYSTEM",
        "system_retention/1",
        &format!(
            "Polisi penahanan: enabled={}, audit={} hari, mail={} hari",
            pol.enabled, pol.audit_days, pol.mail_days
        ),
    )
    .await;
    Ok(Json(json!(pol)))
}

/// POST /api/admin/retention/run — jalankan penahanan sekarang (ikut polisi).
/// Jika dual-control aktif → enqueue (gelung auto 6 jam kekal terus — polisi sudah diluluskan).
pub async fn retention_run(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
) -> Result<Json<Value>, AppError> {
    me.require(perms::AUDIT_LIHAT)?;
    if state.dual_control {
        let id = crate::services::dual_control::enqueue(
            &state.db,
            crate::services::dual_control::ACTION_RETENTION_RUN,
            json!({}),
            me.id,
        )
        .await?;
        crate::services::dual_control::notify_supers(
            &state,
            id,
            crate::services::dual_control::ACTION_RETENTION_RUN,
            me.id,
        )
        .await;
        audit_admin(
            &state,
            &me,
            &ctx,
            "CREATE",
            "SYSTEM",
            "dual-control",
            &format!("system.retention_run dimohon dual_id={id}"),
        )
        .await;
        return Ok(Json(crate::services::dual_control::pending_response(
            id,
            crate::services::dual_control::ACTION_RETENTION_RUN,
        )));
    }
    let r = crate::services::retention::run_once(&state.db).await?;
    audit_admin(
        &state,
        &me,
        &ctx,
        "DELETE",
        "SYSTEM",
        "system_retention/run",
        &format!(
            "Penahanan manual: audit={}, mail={}",
            r.audit_deleted, r.mail_deleted
        ),
    )
    .await;
    Ok(Json(json!({ "status": "ok", "result": r })))
}
