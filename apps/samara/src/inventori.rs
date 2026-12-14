//! Modul domain: Inventori / Aset — CRUD + carian.
//! Gate modul + kebenaran `inventori.lihat` / `inventori.urus`; audit pada tulis.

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

pub const KOD: &str = "inventori";

pub mod perms {
    pub const LIHAT: &str = "inventori.lihat";
    pub const URUS: &str = "inventori.urus";
}

const STATUSES: &[&str] = &["AKTIF", "ROSAK", "LUPUS", "DIPINJAM"];
const AUDIT_MOD: &str = "INVENTORI";

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Aset {
    pub id: Uuid,
    pub kod: String,
    pub nama: String,
    pub kategori: Option<String>,
    pub lokasi: Option<String>,
    pub status: String,
    pub kuantiti: i32,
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
}
fn d_page() -> i64 {
    1
}
fn d_pp() -> i64 {
    10
}

#[derive(Debug, Deserialize)]
pub struct CreateAset {
    pub kod: String,
    pub nama: String,
    pub kategori: Option<String>,
    pub lokasi: Option<String>,
    pub status: Option<String>,
    pub kuantiti: Option<i32>,
    pub catatan: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateAset {
    pub nama: Option<String>,
    pub kategori: Option<String>,
    pub lokasi: Option<String>,
    pub status: Option<String>,
    pub kuantiti: Option<i32>,
    pub catatan: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/inventori", get(page))
        .route("/api/inventori/aset", get(list).post(create))
        .route("/api/inventori/aset/export.csv", get(export_csv))
        .route(
            "/api/inventori/aset/:id",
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
        Err(AppError::BadRequest("Status aset tidak sah.".into()))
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
        "SELECT COUNT(*) FROM inventori_aset
           WHERE ($1::text IS NULL OR nama ILIKE '%' || $1 || '%' OR kod ILIKE '%' || $1 || '%'
                  OR COALESCE(kategori,'') ILIKE '%' || $1 || '%'
                  OR COALESCE(lokasi,'') ILIKE '%' || $1 || '%')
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

    let rows: Vec<Aset> = sqlx::query_as(&format!(
        "SELECT id, kod, nama, kategori, lokasi, status, kuantiti, catatan,
                  created_by, created_at, updated_at
           FROM inventori_aset
           WHERE ($1::text IS NULL OR nama ILIKE '%' || $1 || '%' OR kod ILIKE '%' || $1 || '%'
                  OR COALESCE(kategori,'') ILIKE '%' || $1 || '%'
                  OR COALESCE(lokasi,'') ILIKE '%' || $1 || '%')
             AND ($2::text IS NULL OR status = $2)
             {scope_sql}
           ORDER BY updated_at DESC
           LIMIT $7 OFFSET $8"
    ))
    .bind(needle)
    .bind(status)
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
        "data": rows,
        "page": page,
        "per_page": pp,
        "total": total,
        "total_pages": pages.max(1),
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
    if let Some(st) = status {
        validate_status(st)?;
    }

    let scope = samara_core::services::jabatan_scope::ScopeParams::resolve(&u, true);
    let scope_sql = samara_core::services::jabatan_scope::sql_and_created_by(3);
    let (own, oid, unit, jab) = samara_core::services::jabatan_scope::scope_binds(&scope);
    let rows: Vec<Aset> = sqlx::query_as(&format!(
        "SELECT id, kod, nama, kategori, lokasi, status, kuantiti, catatan,
                  created_by, created_at, updated_at
           FROM inventori_aset
           WHERE ($1::text IS NULL OR nama ILIKE '%' || $1 || '%' OR kod ILIKE '%' || $1 || '%'
                  OR COALESCE(kategori,'') ILIKE '%' || $1 || '%'
                  OR COALESCE(lokasi,'') ILIKE '%' || $1 || '%')
             AND ($2::text IS NULL OR status = $2)
             {scope_sql}
           ORDER BY kod
           LIMIT 5000"
    ))
    .bind(needle)
    .bind(status)
    .bind(own)
    .bind(oid)
    .bind(unit)
    .bind(jab.as_deref())
    .fetch_all(&s.db)
    .await?;

    let mut out = String::from("kod,nama,kategori,lokasi,status,kuantiti,catatan\n");
    for r in &rows {
        out.push_str(&format!(
            "{},{},{},{},{},{},{}\n",
            csv_cell(&r.kod),
            csv_cell(&r.nama),
            csv_cell(r.kategori.as_deref().unwrap_or("")),
            csv_cell(r.lokasi.as_deref().unwrap_or("")),
            csv_cell(&r.status),
            r.kuantiti,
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
        "attachment; filename=\"inventori_aset.csv\""
            .parse()
            .unwrap(),
    );
    Ok((headers, out).into_response())
}

async fn get_one(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Aset>, AppError> {
    gate(&s).await?;
    require_lihat(&u)?;
    let row: Option<Aset> = sqlx::query_as(
        r#"SELECT id, kod, nama, kategori, lokasi, status, kuantiti, catatan,
                  created_by, created_at, updated_at
           FROM inventori_aset WHERE id = $1"#,
    )
    .bind(id)
    .fetch_optional(&s.db)
    .await?;
    let row = row.ok_or(AppError::NotFound)?;
    let cb = row.created_by.unwrap_or(uuid::Uuid::nil());
    let cj = samara_core::services::jabatan_scope::creator_jabatan(&s.db, cb).await?;
    samara_core::services::jabatan_scope::assert_record_access(&u, cb, cj.as_deref(), true)?;
    Ok(Json(row))
}

async fn create(
    State(s): State<AppState>,
    me: AuthUser,
    ctx: ClientCtx,
    Json(p): Json<CreateAset>,
) -> Result<(StatusCode, Json<Aset>), AppError> {
    gate(&s).await?;
    require_urus(&me)?;
    let kod = clean(&p.kod).to_uppercase();
    let nama = clean(&p.nama);
    if kod.is_empty() || kod.len() > 40 {
        return Err(AppError::BadRequest(
            "Kod aset wajib (maks 40 aksara).".into(),
        ));
    }
    if nama.len() < 2 {
        return Err(AppError::BadRequest("Nama aset terlalu pendek.".into()));
    }
    let status = p
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("AKTIF");
    validate_status(status)?;
    let kuantiti = p.kuantiti.unwrap_or(1);
    if kuantiti < 0 {
        return Err(AppError::BadRequest("Kuantiti tidak boleh negatif.".into()));
    }

    let row: Aset = sqlx::query_as(
        r#"INSERT INTO inventori_aset
             (kod, nama, kategori, lokasi, status, kuantiti, catatan, created_by)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
           RETURNING id, kod, nama, kategori, lokasi, status, kuantiti, catatan,
                     created_by, created_at, updated_at"#,
    )
    .bind(&kod)
    .bind(&nama)
    .bind(
        p.kategori
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(p.lokasi.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(status)
    .bind(kuantiti)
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
        &format!("inventori_aset/{}", row.id),
        &format!("Tambah aset: {} ({})", row.nama, row.kod),
    )
    .await;

    Ok((StatusCode::CREATED, Json(row)))
}

async fn update(
    State(s): State<AppState>,
    me: AuthUser,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdateAset>,
) -> Result<Json<Aset>, AppError> {
    gate(&s).await?;
    require_urus(&me)?;
    if let Some(ref st) = p.status {
        validate_status(st.trim())?;
    }
    if let Some(k) = p.kuantiti {
        if k < 0 {
            return Err(AppError::BadRequest("Kuantiti tidak boleh negatif.".into()));
        }
    }
    let nama = p.nama.as_deref().map(clean).filter(|s| !s.is_empty());
    if let Some(ref n) = nama {
        if n.len() < 2 {
            return Err(AppError::BadRequest("Nama aset terlalu pendek.".into()));
        }
    }

    let prev_cb: Option<(Option<uuid::Uuid>,)> =
        sqlx::query_as("SELECT created_by FROM inventori_aset WHERE id = $1")
            .bind(id)
            .fetch_optional(&s.db)
            .await?;
    let Some((cb,)) = prev_cb else {
        return Err(AppError::NotFound);
    };
    let cb = cb.unwrap_or(uuid::Uuid::nil());
    let cj = samara_core::services::jabatan_scope::creator_jabatan(&s.db, cb).await?;
    samara_core::services::jabatan_scope::assert_record_access(&me, cb, cj.as_deref(), true)?;

    let row: Option<Aset> = sqlx::query_as(
        r#"UPDATE inventori_aset SET
             nama      = COALESCE($2, nama),
             kategori  = COALESCE($3, kategori),
             lokasi    = COALESCE($4, lokasi),
             status    = COALESCE($5, status),
             kuantiti  = COALESCE($6, kuantiti),
             catatan   = COALESCE($7, catatan),
             updated_at = NOW()
           WHERE id = $1
           RETURNING id, kod, nama, kategori, lokasi, status, kuantiti, catatan,
                     created_by, created_at, updated_at"#,
    )
    .bind(id)
    .bind(nama.as_deref())
    .bind(p.kategori.as_deref().map(str::trim))
    .bind(p.lokasi.as_deref().map(str::trim))
    .bind(p.status.as_deref().map(str::trim))
    .bind(p.kuantiti)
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
        &format!("inventori_aset/{}", row.id),
        &format!("Kemaskini aset: {} ({})", row.nama, row.kod),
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

    let prev: Option<(String, String, Option<uuid::Uuid>)> =
        sqlx::query_as("SELECT kod, nama, created_by FROM inventori_aset WHERE id = $1")
            .bind(id)
            .fetch_optional(&s.db)
            .await?;
    let Some((kod, nama, cb)) = prev else {
        return Err(AppError::NotFound);
    };
    let cb = cb.unwrap_or(uuid::Uuid::nil());
    let cj = samara_core::services::jabatan_scope::creator_jabatan(&s.db, cb).await?;
    samara_core::services::jabatan_scope::assert_record_access(&me, cb, cj.as_deref(), true)?;

    let n = sqlx::query("DELETE FROM inventori_aset WHERE id = $1")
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
        &format!("inventori_aset/{id}"),
        &format!("Padam aset: {nama} ({kod})"),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

const PAGE: &str = include_str!("../templates/inventori.html");
