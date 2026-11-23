//! Modul domain: Laporan — CRUD + carian (kit `_templates/modul_domain`).
//! Find-replace: `laporan` → kod anda, `Laporan` → tajuk, `LAPORAN` → audit.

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

pub const KOD: &str = "laporan";

pub mod perms {
    pub const LIHAT: &str = "laporan.lihat";
    pub const URUS:  &str = "laporan.urus";
}

const STATUSES: &[&str] = &["AKTIF", "TIDAK_AKTIF", "ARKIB"];
const AUDIT_MOD: &str = "LAPORAN";

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Rekod {
    pub id:         Uuid,
    pub kod:        String,
    pub nama:       String,
    pub status:     String,
    pub catatan:    Option<String>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    #[serde(default = "d_page")] pub page:     i64,
    #[serde(default = "d_pp")]   pub per_page: i64,
    pub q:      Option<String>,
    pub status: Option<String>,
}
fn d_page() -> i64 { 1 }
fn d_pp()   -> i64 { 10 }

#[derive(Debug, Deserialize)]
pub struct CreateRekod {
    pub kod:     String,
    pub nama:    String,
    pub status:  Option<String>,
    pub catatan: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateRekod {
    pub nama:    Option<String>,
    pub status:  Option<String>,
    pub catatan: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/laporan", get(page))
        .route("/api/laporan/rekod", get(list).post(create))
        .route(
            "/api/laporan/rekod/:id",
            get(get_one).patch(update).delete(delete),
        )
}

fn clean(s: &str) -> String { s.trim().to_owned() }

fn validate_status(s: &str) -> Result<(), AppError> {
    if STATUSES.contains(&s) { Ok(()) }
    else { Err(AppError::BadRequest("Status tidak sah.".into())) }
}

async fn gate(s: &AppState) -> Result<(), AppError> {
    modules::ensure_enabled(s, KOD)
}

fn require_lihat(u: &AuthUser) -> Result<(), AppError> {
    if u.can(perms::LIHAT) || u.can(perms::URUS) { Ok(()) }
    else { Err(AppError::Forbidden) }
}

fn require_urus(u: &AuthUser) -> Result<(), AppError> {
    u.require(perms::URUS)
}

async fn page(
    State(s): State<AppState>,
    PageUser(_): PageUser,
) -> Result<Html<String>, AppError> {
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
    if let Some(st) = status { validate_status(st)?; }

    let (total,): (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*) FROM laporan_rekod
           WHERE ($1::text IS NULL OR nama ILIKE '%' || $1 || '%' OR kod ILIKE '%' || $1 || '%')
             AND ($2::text IS NULL OR status = $2)"#,
    )
    .bind(needle).bind(status)
    .fetch_one(&s.db).await?;

    let rows: Vec<Rekod> = sqlx::query_as(
        r#"SELECT id, kod, nama, status, catatan, created_by, created_at, updated_at
           FROM laporan_rekod
           WHERE ($1::text IS NULL OR nama ILIKE '%' || $1 || '%' OR kod ILIKE '%' || $1 || '%')
             AND ($2::text IS NULL OR status = $2)
           ORDER BY updated_at DESC
           LIMIT $3 OFFSET $4"#,
    )
    .bind(needle).bind(status).bind(pp).bind(offset)
    .fetch_all(&s.db).await?;

    let pages = ((total as f64) / (pp as f64)).ceil() as i64;
    Ok(Json(json!({
        "data": rows, "page": page, "per_page": pp,
        "total": total, "total_pages": pages.max(1),
    })))
}

async fn get_one(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Rekod>, AppError> {
    gate(&s).await?;
    require_lihat(&u)?;
    let row: Option<Rekod> = sqlx::query_as(
        r#"SELECT id, kod, nama, status, catatan, created_by, created_at, updated_at
           FROM laporan_rekod WHERE id = $1"#,
    )
    .bind(id).fetch_optional(&s.db).await?;
    Ok(Json(row.ok_or(AppError::NotFound)?))
}

async fn create(
    State(s): State<AppState>,
    me: AuthUser,
    ctx: ClientCtx,
    Json(p): Json<CreateRekod>,
) -> Result<(StatusCode, Json<Rekod>), AppError> {
    gate(&s).await?;
    require_urus(&me)?;
    let kod = clean(&p.kod).to_uppercase();
    let nama = clean(&p.nama);
    if kod.is_empty() || kod.len() > 40 {
        return Err(AppError::BadRequest("Kod wajib (maks 40 aksara).".into()));
    }
    if nama.len() < 2 {
        return Err(AppError::BadRequest("Nama terlalu pendek.".into()));
    }
    let status = p.status.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("AKTIF");
    validate_status(status)?;

    let row: Rekod = sqlx::query_as(
        r#"INSERT INTO laporan_rekod (kod, nama, status, catatan, created_by)
           VALUES ($1,$2,$3,$4,$5)
           RETURNING id, kod, nama, status, catatan, created_by, created_at, updated_at"#,
    )
    .bind(&kod).bind(&nama).bind(status)
    .bind(p.catatan.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(me.id)
    .fetch_one(&s.db).await?;

    audit_admin(
        &s, &me, &ctx, "CREATE", AUDIT_MOD,
        &format!("laporan_rekod/{}", row.id),
        &format!("Tambah: {} ({})", row.nama, row.kod),
    ).await;

    Ok((StatusCode::CREATED, Json(row)))
}

async fn update(
    State(s): State<AppState>,
    me: AuthUser,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdateRekod>,
) -> Result<Json<Rekod>, AppError> {
    gate(&s).await?;
    require_urus(&me)?;
    if let Some(ref st) = p.status {
        validate_status(st.trim())?;
    }
    let nama = p.nama.as_deref().map(clean).filter(|s| !s.is_empty());
    if let Some(ref n) = nama {
        if n.len() < 2 {
            return Err(AppError::BadRequest("Nama terlalu pendek.".into()));
        }
    }

    let row: Option<Rekod> = sqlx::query_as(
        r#"UPDATE laporan_rekod SET
             nama       = COALESCE($2, nama),
             status     = COALESCE($3, status),
             catatan    = COALESCE($4, catatan),
             updated_at = NOW()
           WHERE id = $1
           RETURNING id, kod, nama, status, catatan, created_by, created_at, updated_at"#,
    )
    .bind(id)
    .bind(nama.as_deref())
    .bind(p.status.as_deref().map(str::trim))
    .bind(p.catatan.as_deref().map(str::trim))
    .fetch_optional(&s.db).await?;

    let row = row.ok_or(AppError::NotFound)?;
    audit_admin(
        &s, &me, &ctx, "UPDATE", AUDIT_MOD,
        &format!("laporan_rekod/{}", row.id),
        &format!("Kemaskini: {} ({})", row.nama, row.kod),
    ).await;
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

    let prev: Option<(String, String)> = sqlx::query_as(
        "SELECT kod, nama FROM laporan_rekod WHERE id = $1",
    )
    .bind(id).fetch_optional(&s.db).await?;
    let Some((kod, nama)) = prev else { return Err(AppError::NotFound); };

    let n = sqlx::query("DELETE FROM laporan_rekod WHERE id = $1")
        .bind(id).execute(&s.db).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }

    audit_admin(
        &s, &me, &ctx, "DELETE", AUDIT_MOD,
        &format!("laporan_rekod/{id}"),
        &format!("Padam: {nama} ({kod})"),
    ).await;
    Ok(StatusCode::NO_CONTENT)
}

const PAGE: &str = include_str!("../templates/laporan.html");
