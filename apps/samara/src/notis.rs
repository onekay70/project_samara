//! Notis / pengumuman dalaman — PEGAWAI / SUPER_ADMIN.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::Html,
    routing::get,
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::FromRow;
use uuid::Uuid;

use samara_core::{
    app::html_page,
    error::AppError,
    middleware::{audit_admin, AuthUser, ClientCtx, PageUser},
    services::modules,
    state::AppState,
};

pub const KOD: &str = "notis";

pub mod perms {
    pub const LIHAT: &str = "notis.lihat";
    pub const URUS: &str = "notis.urus";
}

const PRIORITI: &[&str] = &["NORMAL", "PENTING", "SEGERA"];
const STATUSES: &[&str] = &["DRAF", "DITERBITKAN", "ARKIB"];
const AUDIT_MOD: &str = "NOTIS";

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Rekod {
    pub id: Uuid,
    pub tajuk: String,
    pub kandungan: String,
    pub prioriti: String,
    pub status: String,
    pub created_by: Option<Uuid>,
    pub diterbit_pada: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    #[serde(default = "d_page")]
    pub page: i64,
    #[serde(default = "d_pp")]
    pub per_page: i64,
    pub q: Option<String>,
    pub status: Option<String>,
}
fn d_page() -> i64 {
    1
}
fn d_pp() -> i64 {
    10
}

#[derive(Debug, Deserialize)]
pub struct CreateBody {
    pub tajuk: String,
    pub kandungan: String,
    pub prioriti: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateBody {
    pub tajuk: Option<String>,
    pub kandungan: Option<String>,
    pub prioriti: Option<String>,
    pub status: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/notis", get(page))
        .route("/api/notis", get(list).post(create))
        .route("/api/notis/:id", get(get_one).patch(update).delete(delete))
}

fn clean(s: &str) -> String {
    s.trim().to_owned()
}
fn validate_prioriti(s: &str) -> Result<(), AppError> {
    if PRIORITI.contains(&s) {
        Ok(())
    } else {
        Err(AppError::BadRequest("Prioriti tidak sah.".into()))
    }
}
fn validate_status(s: &str) -> Result<(), AppError> {
    if STATUSES.contains(&s) {
        Ok(())
    } else {
        Err(AppError::BadRequest("Status tidak sah.".into()))
    }
}
async fn gate(s: &AppState) -> Result<(), AppError> {
    modules::ensure_enabled(s, KOD).await
}
fn require_lihat(u: &AuthUser) -> Result<(), AppError> {
    if u.can(perms::LIHAT) || u.can(perms::URUS) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}
fn require_urus(u: &AuthUser) -> Result<(), AppError> {
    u.require(perms::URUS)
}

async fn page(State(s): State<AppState>, PageUser(_): PageUser) -> Result<Html<String>, AppError> {
    gate(&s).await?;
    Ok(html_page(PAGE, &s.app_name))
}

async fn list(
    State(s): State<AppState>,
    u: AuthUser,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, AppError> {
    gate(&s).await?;
    require_lihat(&u)?;
    let page = q.page.max(1);
    let pp = q.per_page.clamp(1, 50);
    let offset = (page - 1) * pp;
    let needle = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let status = q.status.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if let Some(st) = status {
        validate_status(st)?;
    }

    let scope = samara_core::services::jabatan_scope::ScopeParams::resolve(&u, true);
    let scope_sql = samara_core::services::jabatan_scope::sql_and_created_by(3);
    let (own, oid, unit, jab) = samara_core::services::jabatan_scope::scope_binds(&scope);

    let (total,): (i64,) = sqlx::query_as(&format!(
        "SELECT COUNT(*) FROM notis_dalaman
           WHERE ($1::text IS NULL OR tajuk ILIKE '%'||$1||'%' OR kandungan ILIKE '%'||$1||'%')
             AND ($2::text IS NULL OR status = $2)
             {scope_sql}"
    ))
    .bind(needle)
    .bind(status)
    .bind(own)
    .bind(oid)
    .bind(unit)
    .bind(jab.as_deref())
    .fetch_one(&s.db)
    .await?;

    let rows: Vec<Rekod> = sqlx::query_as(&format!(
        "SELECT id, tajuk, kandungan, prioriti, status, created_by, diterbit_pada, created_at, updated_at
           FROM notis_dalaman
           WHERE ($1::text IS NULL OR tajuk ILIKE '%'||$1||'%' OR kandungan ILIKE '%'||$1||'%')
             AND ($2::text IS NULL OR status = $2)
             {scope_sql}
           ORDER BY updated_at DESC LIMIT $7 OFFSET $8"
    )).bind(needle).bind(status)
    .bind(own).bind(oid).bind(unit).bind(jab.as_deref())
    .bind(pp).bind(offset).fetch_all(&s.db).await?;

    let pages = ((total as f64) / (pp as f64)).ceil() as i64;
    Ok(Json(
        json!({ "data": rows, "page": page, "per_page": pp, "total": total, "total_pages": pages.max(1) }),
    ))
}

async fn get_one(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Rekod>, AppError> {
    gate(&s).await?;
    require_lihat(&u)?;
    let row: Option<Rekod> = sqlx::query_as(
        "SELECT id, tajuk, kandungan, prioriti, status, created_by, diterbit_pada, created_at, updated_at FROM notis_dalaman WHERE id = $1",
    ).bind(id).fetch_optional(&s.db).await?;
    let row = row.ok_or(AppError::NotFound)?;
    let cb = row.created_by.unwrap_or(Uuid::nil());
    let cj = samara_core::services::jabatan_scope::creator_jabatan(&s.db, cb).await?;
    samara_core::services::jabatan_scope::assert_record_access(&u, cb, cj.as_deref(), true)?;
    Ok(Json(row))
}

async fn create(
    State(s): State<AppState>,
    me: AuthUser,
    ctx: ClientCtx,
    Json(p): Json<CreateBody>,
) -> Result<(StatusCode, Json<Rekod>), AppError> {
    gate(&s).await?;
    require_urus(&me)?;
    let tajuk = clean(&p.tajuk);
    let kandungan = clean(&p.kandungan);
    if tajuk.len() < 2 || kandungan.is_empty() {
        return Err(AppError::BadRequest("Tajuk dan kandungan wajib.".into()));
    }
    let prioriti = p
        .prioriti
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("NORMAL");
    validate_prioriti(prioriti)?;
    let status = p
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("DRAF");
    validate_status(status)?;

    let row: Rekod = sqlx::query_as(
        r#"INSERT INTO notis_dalaman (tajuk, kandungan, prioriti, status, created_by, diterbit_pada)
           VALUES ($1,$2,$3,$4,$5, CASE WHEN $4 = 'DITERBITKAN' THEN NOW() ELSE NULL END)
           RETURNING id, tajuk, kandungan, prioriti, status, created_by, diterbit_pada, created_at, updated_at"#,
    )
    .bind(&tajuk).bind(&kandungan).bind(prioriti).bind(status).bind(me.id)
    .fetch_one(&s.db).await?;

    audit_admin(
        &s,
        &me,
        &ctx,
        "CREATE",
        AUDIT_MOD,
        &format!("notis/{}", row.id),
        &format!("Tambah notis: {}", row.tajuk),
    )
    .await;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn update(
    State(s): State<AppState>,
    me: AuthUser,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdateBody>,
) -> Result<Json<Rekod>, AppError> {
    gate(&s).await?;
    require_urus(&me)?;
    if let Some(ref pr) = p.prioriti {
        validate_prioriti(pr.trim())?;
    }
    if let Some(ref st) = p.status {
        validate_status(st.trim())?;
    }
    let tajuk = p.tajuk.as_deref().map(clean).filter(|s| !s.is_empty());
    let kandungan = p.kandungan.as_deref().map(clean).filter(|s| !s.is_empty());

    let row: Option<Rekod> = sqlx::query_as(
        r#"UPDATE notis_dalaman SET
             tajuk = COALESCE($2, tajuk),
             kandungan = COALESCE($3, kandungan),
             prioriti = COALESCE($4, prioriti),
             status = COALESCE($5, status),
             diterbit_pada = CASE
               WHEN COALESCE($5, status) = 'DITERBITKAN' AND diterbit_pada IS NULL THEN NOW()
               ELSE diterbit_pada
             END,
             updated_at = NOW()
           WHERE id = $1
           RETURNING id, tajuk, kandungan, prioriti, status, created_by, diterbit_pada, created_at, updated_at"#,
    )
    .bind(id).bind(tajuk.as_deref()).bind(kandungan.as_deref())
    .bind(p.prioriti.as_deref().map(str::trim))
    .bind(p.status.as_deref().map(str::trim))
    .fetch_optional(&s.db).await?;

    let row = row.ok_or(AppError::NotFound)?;
    audit_admin(
        &s,
        &me,
        &ctx,
        "UPDATE",
        AUDIT_MOD,
        &format!("notis/{id}"),
        &format!("Kemaskini notis: {}", row.tajuk),
    )
    .await;
    Ok(Json(row))
}

async fn delete(
    State(s): State<AppState>,
    me: AuthUser,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    gate(&s).await?;
    require_urus(&me)?;
    let prev: Option<(String,)> = sqlx::query_as("SELECT tajuk FROM notis_dalaman WHERE id = $1")
        .bind(id)
        .fetch_optional(&s.db)
        .await?;
    let Some((tajuk,)) = prev else {
        return Err(AppError::NotFound);
    };
    sqlx::query("DELETE FROM notis_dalaman WHERE id = $1")
        .bind(id)
        .execute(&s.db)
        .await?;
    audit_admin(
        &s,
        &me,
        &ctx,
        "DELETE",
        AUDIT_MOD,
        &format!("notis/{id}"),
        &format!("Padam notis: {tajuk}"),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

const PAGE: &str = include_str!("../templates/notis.html");
