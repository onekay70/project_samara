//! Penyelenggaraan aset — dalaman (PEGAWAI / SUPER_ADMIN).

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::Html,
    routing::get,
    Json, Router,
};
use chrono::{DateTime, NaiveDate, Utc};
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

pub const KOD: &str = "penyelenggaraan";

pub mod perms {
    pub const LIHAT: &str = "penyelenggaraan.lihat";
    pub const URUS: &str = "penyelenggaraan.urus";
}

const JENIS: &[&str] = &["PREVENTIF", "PEMBAIKAN", "PEMERIKSAAN"];
const STATUSES: &[&str] = &["DIRANCANG", "BERJALAN", "SELESAI", "DIBATALKAN"];
const AUDIT_MOD: &str = "PENYELENGGARAAN";

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Rekod {
    pub id: Uuid,
    pub aset_id: Option<Uuid>,
    pub aset_kod: Option<String>,
    pub aset_nama: Option<String>,
    pub tajuk: String,
    pub jenis: String,
    pub status: String,
    pub tarikh_jadual: Option<NaiveDate>,
    pub tarikh_siap: Option<NaiveDate>,
    pub kos: Option<f64>,
    pub catatan: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct AsetPilihan {
    pub id: Uuid,
    pub kod: String,
    pub nama: String,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    #[serde(default = "d_page")]
    pub page: i64,
    #[serde(default = "d_pp")]
    pub per_page: i64,
    pub q: Option<String>,
    pub status: Option<String>,
    pub jenis: Option<String>,
}
fn d_page() -> i64 {
    1
}
fn d_pp() -> i64 {
    10
}

#[derive(Debug, Deserialize)]
pub struct CreateBody {
    pub aset_id: Option<Uuid>,
    pub tajuk: String,
    pub jenis: Option<String>,
    pub status: Option<String>,
    pub tarikh_jadual: Option<NaiveDate>,
    pub tarikh_siap: Option<NaiveDate>,
    pub kos: Option<f64>,
    pub catatan: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateBody {
    pub aset_id: Option<Uuid>,
    pub tajuk: Option<String>,
    pub jenis: Option<String>,
    pub status: Option<String>,
    pub tarikh_jadual: Option<NaiveDate>,
    pub tarikh_siap: Option<NaiveDate>,
    pub kos: Option<f64>,
    pub catatan: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/penyelenggaraan", get(page))
        .route("/api/penyelenggaraan", get(list).post(create))
        .route("/api/penyelenggaraan/aset-pilihan", get(aset_pilihan))
        .route(
            "/api/penyelenggaraan/:id",
            get(get_one).patch(update).delete(delete),
        )
}

fn clean(s: &str) -> String {
    s.trim().to_owned()
}

fn validate_jenis(s: &str) -> Result<(), AppError> {
    if JENIS.contains(&s) {
        Ok(())
    } else {
        Err(AppError::BadRequest("Jenis tidak sah.".into()))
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

const SELECT: &str = r#"
    SELECT p.id, p.aset_id, a.kod AS aset_kod, a.nama AS aset_nama,
           p.tajuk, p.jenis, p.status, p.tarikh_jadual, p.tarikh_siap,
           (p.kos)::float8 AS kos, p.catatan, p.created_by, p.created_at, p.updated_at
    FROM penyelenggaraan p
    LEFT JOIN inventori_aset a ON a.id = p.aset_id
"#;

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
    let jenis = q.jenis.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if let Some(st) = status {
        validate_status(st)?;
    }
    if let Some(j) = jenis {
        validate_jenis(j)?;
    }

    let scope = samara_core::services::jabatan_scope::ScopeParams::resolve(&u, true);
    let scope_sql = samara_core::services::jabatan_scope::sql_and_created_by_col("p.created_by", 4);
    let (own, oid, unit, jab) = samara_core::services::jabatan_scope::scope_binds(&scope);

    let (total,): (i64,) = sqlx::query_as(&format!(
        "SELECT COUNT(*) FROM penyelenggaraan p
           LEFT JOIN inventori_aset a ON a.id = p.aset_id
           WHERE ($1::text IS NULL OR p.tajuk ILIKE '%'||$1||'%' OR COALESCE(a.kod,'') ILIKE '%'||$1||'%')
             AND ($2::text IS NULL OR p.status = $2)
             AND ($3::text IS NULL OR p.jenis = $3)
             {scope_sql}"
    )).bind(needle).bind(status).bind(jenis)
    .bind(own).bind(oid).bind(unit).bind(jab.as_deref())
    .fetch_one(&s.db).await?;

    let rows: Vec<Rekod> = sqlx::query_as(&format!(
        "{SELECT}
         WHERE ($1::text IS NULL OR p.tajuk ILIKE '%'||$1||'%' OR COALESCE(a.kod,'') ILIKE '%'||$1||'%')
           AND ($2::text IS NULL OR p.status = $2)
           AND ($3::text IS NULL OR p.jenis = $3)
           {scope_sql}
         ORDER BY p.updated_at DESC LIMIT $8 OFFSET $9"
    )).bind(needle).bind(status).bind(jenis)
    .bind(own).bind(oid).bind(unit).bind(jab.as_deref())
    .bind(pp).bind(offset).fetch_all(&s.db).await?;

    let pages = ((total as f64) / (pp as f64)).ceil() as i64;
    Ok(Json(
        json!({ "data": rows, "page": page, "per_page": pp, "total": total, "total_pages": pages.max(1) }),
    ))
}

async fn aset_pilihan(
    State(s): State<AppState>,
    u: AuthUser,
) -> Result<Json<Vec<AsetPilihan>>, AppError> {
    gate(&s).await?;
    require_lihat(&u)?;
    let scope = samara_core::services::jabatan_scope::ScopeParams::resolve(&u, true);
    let scope_sql = samara_core::services::jabatan_scope::sql_and_created_by(1);
    let (own, oid, unit, jab) = samara_core::services::jabatan_scope::scope_binds(&scope);
    let rows = sqlx::query_as(&format!(
        "SELECT id, kod, nama, status FROM inventori_aset
         WHERE TRUE {scope_sql}
         ORDER BY kod LIMIT 500"
    ))
    .bind(own)
    .bind(oid)
    .bind(unit)
    .bind(jab.as_deref())
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

async fn get_one(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Rekod>, AppError> {
    gate(&s).await?;
    require_lihat(&u)?;
    let row: Option<Rekod> = sqlx::query_as(&format!("{SELECT} WHERE p.id = $1"))
        .bind(id)
        .fetch_optional(&s.db)
        .await?;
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
    if tajuk.len() < 2 {
        return Err(AppError::BadRequest("Tajuk terlalu pendek.".into()));
    }
    let jenis = p
        .jenis
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("PEMBAIKAN");
    validate_jenis(jenis)?;
    let status = p
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("DIRANCANG");
    validate_status(status)?;

    let id: (Uuid,) = sqlx::query_as(
        r#"INSERT INTO penyelenggaraan
             (aset_id, tajuk, jenis, status, tarikh_jadual, tarikh_siap, kos, catatan, created_by)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9) RETURNING id"#,
    )
    .bind(p.aset_id)
    .bind(&tajuk)
    .bind(jenis)
    .bind(status)
    .bind(p.tarikh_jadual)
    .bind(p.tarikh_siap)
    .bind(p.kos)
    .bind(
        p.catatan
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(me.id)
    .fetch_one(&s.db)
    .await?;

    let row: Rekod = sqlx::query_as(&format!("{SELECT} WHERE p.id = $1"))
        .bind(id.0)
        .fetch_one(&s.db)
        .await?;
    audit_admin(
        &s,
        &me,
        &ctx,
        "CREATE",
        AUDIT_MOD,
        &format!("penyelenggaraan/{}", row.id),
        &format!("Tambah: {}", row.tajuk),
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
    if let Some(ref j) = p.jenis {
        validate_jenis(j.trim())?;
    }
    if let Some(ref st) = p.status {
        validate_status(st.trim())?;
    }
    let tajuk = p.tajuk.as_deref().map(clean).filter(|s| !s.is_empty());

    let n = sqlx::query(
        r#"UPDATE penyelenggaraan SET
             aset_id = COALESCE($2, aset_id),
             tajuk = COALESCE($3, tajuk),
             jenis = COALESCE($4, jenis),
             status = COALESCE($5, status),
             tarikh_jadual = COALESCE($6, tarikh_jadual),
             tarikh_siap = COALESCE($7, tarikh_siap),
             kos = COALESCE($8, kos),
             catatan = COALESCE($9, catatan),
             updated_at = NOW()
           WHERE id = $1"#,
    )
    .bind(id)
    .bind(p.aset_id)
    .bind(tajuk.as_deref())
    .bind(p.jenis.as_deref().map(str::trim))
    .bind(p.status.as_deref().map(str::trim))
    .bind(p.tarikh_jadual)
    .bind(p.tarikh_siap)
    .bind(p.kos)
    .bind(p.catatan.as_deref().map(str::trim))
    .execute(&s.db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(AppError::NotFound);
    }

    let row: Rekod = sqlx::query_as(&format!("{SELECT} WHERE p.id = $1"))
        .bind(id)
        .fetch_one(&s.db)
        .await?;
    audit_admin(
        &s,
        &me,
        &ctx,
        "UPDATE",
        AUDIT_MOD,
        &format!("penyelenggaraan/{id}"),
        &format!("Kemaskini: {}", row.tajuk),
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
    let prev: Option<(String,)> = sqlx::query_as("SELECT tajuk FROM penyelenggaraan WHERE id = $1")
        .bind(id)
        .fetch_optional(&s.db)
        .await?;
    let Some((tajuk,)) = prev else {
        return Err(AppError::NotFound);
    };
    sqlx::query("DELETE FROM penyelenggaraan WHERE id = $1")
        .bind(id)
        .execute(&s.db)
        .await?;
    audit_admin(
        &s,
        &me,
        &ctx,
        "DELETE",
        AUDIT_MOD,
        &format!("penyelenggaraan/{id}"),
        &format!("Padam: {tajuk}"),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

const PAGE: &str = include_str!("../templates/penyelenggaraan.html");
