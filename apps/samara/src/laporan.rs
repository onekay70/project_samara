//! Modul domain: Daftar Laporan — CRUD + carian + eksport CSV.
//! Gate modul + kebenaran `laporan.lihat` / `laporan.urus`; audit pada tulis.

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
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
    services::{csv::safe_cell as csv_cell, modules},
    state::AppState,
};

pub const KOD: &str = "laporan";

pub mod perms {
    pub const LIHAT: &str = "laporan.lihat";
    pub const URUS: &str = "laporan.urus";
}

const STATUSES: &[&str] = &["AKTIF", "TIDAK_AKTIF", "ARKIB"];
const JENIS: &[&str] = &["UMUM", "BULANAN", "TAHUNAN", "ADHOC"];
const AUDIT_MOD: &str = "LAPORAN";

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Rekod {
    pub id: Uuid,
    pub kod: String,
    pub nama: String,
    pub jenis: String,
    pub tempoh: Option<String>,
    pub status: String,
    pub catatan: Option<String>,
    pub created_by: Option<Uuid>,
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
    pub jenis: Option<String>,
}
fn d_page() -> i64 {
    1
}
fn d_pp() -> i64 {
    10
}

#[derive(Debug, Deserialize)]
pub struct CreateRekod {
    pub kod: String,
    pub nama: String,
    pub jenis: Option<String>,
    pub tempoh: Option<String>,
    pub status: Option<String>,
    pub catatan: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateRekod {
    pub nama: Option<String>,
    pub jenis: Option<String>,
    pub tempoh: Option<String>,
    pub status: Option<String>,
    pub catatan: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/laporan", get(page))
        .route("/api/laporan/rekod", get(list).post(create))
        .route("/api/laporan/rekod/export.csv", get(export_csv))
        .route(
            "/api/laporan/rekod/:id",
            get(get_one).patch(update).delete(delete),
        )
}

fn clean(s: &str) -> String {
    s.trim().to_owned()
}

fn validate_status(s: &str) -> Result<(), AppError> {
    if STATUSES.contains(&s) {
        Ok(())
    } else {
        Err(AppError::BadRequest("Status laporan tidak sah.".into()))
    }
}

fn validate_jenis(s: &str) -> Result<(), AppError> {
    if JENIS.contains(&s) {
        Ok(())
    } else {
        Err(AppError::BadRequest("Jenis laporan tidak sah.".into()))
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
    SELECT id, kod, nama, jenis, tempoh, status, catatan,
           created_by, created_at, updated_at
    FROM laporan_rekod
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
    let scope_sql = samara_core::services::jabatan_scope::sql_and_created_by(4);
    let (own, oid, unit, jab) = samara_core::services::jabatan_scope::scope_binds(&scope);

    let (total,): (i64,) = sqlx::query_as(&format!(
        "SELECT COUNT(*) FROM laporan_rekod
           WHERE ($1::text IS NULL
                  OR nama ILIKE '%' || $1 || '%'
                  OR kod ILIKE '%' || $1 || '%'
                  OR COALESCE(tempoh,'') ILIKE '%' || $1 || '%')
             AND ($2::text IS NULL OR status = $2)
             AND ($3::text IS NULL OR jenis = $3)
             {scope_sql}"
    ))
    .bind(needle)
    .bind(status)
    .bind(jenis)
    .bind(own)
    .bind(oid)
    .bind(unit)
    .bind(jab.as_deref())
    .fetch_one(&s.db)
    .await?;

    let rows: Vec<Rekod> = sqlx::query_as(&format!(
        "{SELECT}
         WHERE ($1::text IS NULL
                OR nama ILIKE '%' || $1 || '%'
                OR kod ILIKE '%' || $1 || '%'
                OR COALESCE(tempoh,'') ILIKE '%' || $1 || '%')
           AND ($2::text IS NULL OR status = $2)
           AND ($3::text IS NULL OR jenis = $3)
           {scope_sql}
         ORDER BY updated_at DESC
         LIMIT $8 OFFSET $9"
    ))
    .bind(needle)
    .bind(status)
    .bind(jenis)
    .bind(own)
    .bind(oid)
    .bind(unit)
    .bind(jab.as_deref())
    .bind(pp)
    .bind(offset)
    .fetch_all(&s.db)
    .await?;

    let pages = ((total as f64) / (pp as f64)).ceil() as i64;
    Ok(Json(json!({
        "data": rows, "page": page, "per_page": pp,
        "total": total, "total_pages": pages.max(1),
    })))
}

async fn export_csv(
    State(s): State<AppState>,
    u: AuthUser,
    Query(q): Query<ListQuery>,
) -> Result<Response, AppError> {
    gate(&s).await?;
    require_lihat(&u)?;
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
    let scope_sql = samara_core::services::jabatan_scope::sql_and_created_by(4);
    let (own, oid, unit, jab) = samara_core::services::jabatan_scope::scope_binds(&scope);
    let rows: Vec<Rekod> = sqlx::query_as(&format!(
        "{SELECT}
         WHERE ($1::text IS NULL
                OR nama ILIKE '%' || $1 || '%'
                OR kod ILIKE '%' || $1 || '%'
                OR COALESCE(tempoh,'') ILIKE '%' || $1 || '%')
           AND ($2::text IS NULL OR status = $2)
           AND ($3::text IS NULL OR jenis = $3)
           {scope_sql}
         ORDER BY kod
         LIMIT 5000"
    ))
    .bind(needle)
    .bind(status)
    .bind(jenis)
    .bind(own)
    .bind(oid)
    .bind(unit)
    .bind(jab.as_deref())
    .fetch_all(&s.db)
    .await?;

    let mut out = String::from("kod,nama,jenis,tempoh,status,catatan\n");
    for r in &rows {
        out.push_str(&format!(
            "{},{},{},{},{},{}\n",
            csv_cell(&r.kod),
            csv_cell(&r.nama),
            csv_cell(&r.jenis),
            csv_cell(r.tempoh.as_deref().unwrap_or("")),
            csv_cell(&r.status),
            csv_cell(r.catatan.as_deref().unwrap_or("")),
        ));
    }

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        "text/csv; charset=utf-8".parse().unwrap(),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        "attachment; filename=\"laporan_rekod.csv\""
            .parse()
            .unwrap(),
    );
    Ok((headers, out).into_response())
}

async fn get_one(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Rekod>, AppError> {
    gate(&s).await?;
    require_lihat(&u)?;
    let row: Option<Rekod> = sqlx::query_as(&format!("{SELECT} WHERE id = $1"))
        .bind(id)
        .fetch_optional(&s.db)
        .await?;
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
    let status = p
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("AKTIF");
    validate_status(status)?;
    let jenis = p
        .jenis
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("UMUM");
    validate_jenis(jenis)?;
    let tempoh = p.tempoh.as_deref().map(str::trim).filter(|s| !s.is_empty());

    let row: Rekod = sqlx::query_as(
        r#"INSERT INTO laporan_rekod (kod, nama, jenis, tempoh, status, catatan, created_by)
           VALUES ($1,$2,$3,$4,$5,$6,$7)
           RETURNING id, kod, nama, jenis, tempoh, status, catatan,
                     created_by, created_at, updated_at"#,
    )
    .bind(&kod)
    .bind(&nama)
    .bind(jenis)
    .bind(tempoh)
    .bind(status)
    .bind(
        p.catatan
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(me.id)
    .fetch_one(&s.db)
    .await?;

    audit_admin(
        &s,
        &me,
        &ctx,
        "CREATE",
        AUDIT_MOD,
        &format!("laporan_rekod/{}", row.id),
        &format!("Tambah laporan: {} ({})", row.nama, row.kod),
    )
    .await;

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
    if let Some(ref j) = p.jenis {
        validate_jenis(j.trim())?;
    }
    let nama = p.nama.as_deref().map(clean).filter(|s| !s.is_empty());
    if let Some(ref n) = nama {
        if n.len() < 2 {
            return Err(AppError::BadRequest("Nama terlalu pendek.".into()));
        }
    }
    let tempoh = p.tempoh.as_deref().map(str::trim).filter(|s| !s.is_empty());

    let row: Option<Rekod> = sqlx::query_as(
        r#"UPDATE laporan_rekod SET
             nama       = COALESCE($2, nama),
             jenis      = COALESCE($3, jenis),
             tempoh     = COALESCE($4, tempoh),
             status     = COALESCE($5, status),
             catatan    = COALESCE($6, catatan),
             updated_at = NOW()
           WHERE id = $1
           RETURNING id, kod, nama, jenis, tempoh, status, catatan,
                     created_by, created_at, updated_at"#,
    )
    .bind(id)
    .bind(nama.as_deref())
    .bind(p.jenis.as_deref().map(str::trim))
    .bind(tempoh)
    .bind(p.status.as_deref().map(str::trim))
    .bind(p.catatan.as_deref().map(str::trim))
    .fetch_optional(&s.db)
    .await?;

    let row = row.ok_or(AppError::NotFound)?;
    audit_admin(
        &s,
        &me,
        &ctx,
        "UPDATE",
        AUDIT_MOD,
        &format!("laporan_rekod/{}", row.id),
        &format!("Kemaskini laporan: {} ({})", row.nama, row.kod),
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

    let prev: Option<(String, String)> =
        sqlx::query_as("SELECT kod, nama FROM laporan_rekod WHERE id = $1")
            .bind(id)
            .fetch_optional(&s.db)
            .await?;
    let Some((kod, nama)) = prev else {
        return Err(AppError::NotFound);
    };

    let n = sqlx::query("DELETE FROM laporan_rekod WHERE id = $1")
        .bind(id)
        .execute(&s.db)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(AppError::NotFound);
    }

    audit_admin(
        &s,
        &me,
        &ctx,
        "DELETE",
        AUDIT_MOD,
        &format!("laporan_rekod/{id}"),
        &format!("Padam laporan: {nama} ({kod})"),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

const PAGE: &str = include_str!("../templates/laporan.html");
