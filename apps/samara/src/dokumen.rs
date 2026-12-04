//! Dokumen / fail — pegawai urus; awam baca skop AWAM+AKTIF.
//! Sokong pautan luaran **atau** muat naik fail sebenar (`UPLOAD_DIR/dokumen`).

use axum::{
    body::Body,
    extract::{Multipart, Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::FromRow;
use uuid::Uuid;

use samara_core::{
    app::{env_flag, html_page},
    error::AppError,
    middleware::{audit_admin, AuthUser, ClientCtx, PageUser},
    services::modules,
    services::uploads,
    services::validation::validate_public_url_opt,
    state::AppState,
};

fn allow_http_local() -> bool {
    !env_flag("SESSION_SECURE")
}

pub const KOD: &str = "dokumen";

pub mod perms {
    pub const LIHAT: &str = "dokumen.lihat";
    pub const URUS: &str = "dokumen.urus";
}

const SKOP: &[&str] = &["DALAMAN", "AWAM"];
const STATUSES: &[&str] = &["DRAF", "AKTIF", "ARKIB"];
const AUDIT_MOD: &str = "DOKUMEN";

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Rekod {
    pub id: Uuid,
    pub tajuk: String,
    pub keterangan: Option<String>,
    pub fail_nama: Option<String>,
    pub fail_url: Option<String>,
    pub skop: String,
    pub status: String,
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
    pub skop: Option<String>,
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
    pub keterangan: Option<String>,
    pub fail_nama: Option<String>,
    pub fail_url: Option<String>,
    pub skop: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateBody {
    pub tajuk: Option<String>,
    pub keterangan: Option<String>,
    pub fail_nama: Option<String>,
    pub fail_url: Option<String>,
    pub skop: Option<String>,
    pub status: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/dokumen", get(page))
        .route("/api/dokumen", get(list).post(create))
        .route("/api/dokumen/upload", post(upload_file))
        .route("/api/dokumen/fail/:nama", get(download_file))
        .route(
            "/api/dokumen/:id",
            get(get_one).patch(update).delete(delete),
        )
}

fn clean(s: &str) -> String {
    s.trim().to_owned()
}
fn validate_skop(s: &str) -> Result<(), AppError> {
    if SKOP.contains(&s) {
        Ok(())
    } else {
        Err(AppError::BadRequest("Skop tidak sah.".into()))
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
fn is_pengurus(u: &AuthUser) -> bool {
    u.can(perms::URUS) || u.is_super()
}
fn boleh_baca(u: &AuthUser) -> bool {
    u.can(perms::LIHAT) || u.can(perms::URUS) || u.is_super()
}

/// Normalisasi fail_nama/fail_url: jika fail_nama ialah nama tersimpan, pastikan URL muat turun dalaman.
fn resolve_fail_fields(
    fail_nama: Option<&str>,
    fail_url: Option<&str>,
) -> Result<(Option<String>, Option<String>), AppError> {
    let nama = fail_nama.map(str::trim).filter(|s| !s.is_empty());
    let url_raw = fail_url.map(str::trim).filter(|s| !s.is_empty());

    if let Some(n) = nama {
        if uploads::looks_like_stored(n) {
            let url = format!("/api/dokumen/fail/{n}");
            return Ok((Some(n.to_string()), Some(url)));
        }
    }

    let url = match url_raw {
        Some(u) if u.starts_with("/api/dokumen/fail/") => {
            let stored = u.trim_start_matches("/api/dokumen/fail/");
            uploads::validate_stored_name(stored).map_err(AppError::BadRequest)?;
            Some(format!("/api/dokumen/fail/{stored}"))
        }
        Some(u) => validate_public_url_opt(Some(u), allow_http_local())?,
        None => None,
    };

    Ok((nama.map(str::to_string), url))
}

fn stored_from_row(fail_nama: Option<&str>, fail_url: Option<&str>) -> Option<String> {
    if let Some(n) = fail_nama.filter(|s| uploads::looks_like_stored(s)) {
        return Some(n.to_string());
    }
    if let Some(u) = fail_url.filter(|s| s.starts_with("/api/dokumen/fail/")) {
        let stored = u.trim_start_matches("/api/dokumen/fail/");
        if uploads::looks_like_stored(stored) {
            return Some(stored.to_string());
        }
    }
    None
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
    if !boleh_baca(&u) {
        return Err(AppError::Forbidden);
    }
    let page = q.page.max(1);
    let pp = q.per_page.clamp(1, 50);
    let offset = (page - 1) * pp;
    let needle = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let status = q.status.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let skop = q.skop.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if let Some(st) = status {
        validate_status(st)?;
    }
    if let Some(sk) = skop {
        validate_skop(sk)?;
    }
    let awam_only = !is_pengurus(&u);
    let scope = samara_core::services::jabatan_scope::ScopeParams::resolve(&u, is_pengurus(&u));
    let (own, oid, unit, jab) = samara_core::services::jabatan_scope::scope_binds(&scope);
    // AWAM+AKTIF sentiasa nampak; DALAMAN ikut skop jabatan (pengurus).

    let (total,): (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*) FROM dokumen
           WHERE ($1::text IS NULL OR tajuk ILIKE '%'||$1||'%' OR COALESCE(keterangan,'') ILIKE '%'||$1||'%')
             AND ($2::text IS NULL OR status = $2)
             AND ($3::text IS NULL OR skop = $3)
             AND (
               (skop = 'AWAM' AND status = 'AKTIF')
               OR (
                 NOT $4
                 AND (
                   (NOT $5 AND NOT $7)
                   OR ($5 AND created_by = $6)
                   OR ($7 AND EXISTS (
                     SELECT 1 FROM users cu WHERE cu.id = created_by
                       AND NULLIF(BTRIM(cu.jabatan), '') = $8))
                 )
               )
             )"#,
    )
    .bind(needle).bind(status).bind(skop).bind(awam_only)
    .bind(own).bind(oid).bind(unit).bind(jab.as_deref())
    .fetch_one(&s.db).await?;

    let rows: Vec<Rekod> = sqlx::query_as(
        r#"SELECT id, tajuk, keterangan, fail_nama, fail_url, skop, status, created_by, created_at, updated_at
           FROM dokumen
           WHERE ($1::text IS NULL OR tajuk ILIKE '%'||$1||'%' OR COALESCE(keterangan,'') ILIKE '%'||$1||'%')
             AND ($2::text IS NULL OR status = $2)
             AND ($3::text IS NULL OR skop = $3)
             AND (
               (skop = 'AWAM' AND status = 'AKTIF')
               OR (
                 NOT $4
                 AND (
                   (NOT $5 AND NOT $7)
                   OR ($5 AND created_by = $6)
                   OR ($7 AND EXISTS (
                     SELECT 1 FROM users cu WHERE cu.id = created_by
                       AND NULLIF(BTRIM(cu.jabatan), '') = $8))
                 )
               )
             )
           ORDER BY updated_at DESC LIMIT $9 OFFSET $10"#,
    )
    .bind(needle).bind(status).bind(skop).bind(awam_only)
    .bind(own).bind(oid).bind(unit).bind(jab.as_deref())
    .bind(pp).bind(offset)
    .fetch_all(&s.db).await?;

    let pages = ((total as f64) / (pp as f64)).ceil() as i64;
    Ok(Json(json!({
        "data": rows, "page": page, "per_page": pp, "total": total, "total_pages": pages.max(1),
        "boleh_urus": is_pengurus(&u),
    })))
}

async fn get_one(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Rekod>, AppError> {
    gate(&s).await?;
    if !boleh_baca(&u) {
        return Err(AppError::Forbidden);
    }
    let row: Option<Rekod> = sqlx::query_as(
        "SELECT id, tajuk, keterangan, fail_nama, fail_url, skop, status, created_by, created_at, updated_at FROM dokumen WHERE id = $1",
    ).bind(id).fetch_optional(&s.db).await?;
    let row = row.ok_or(AppError::NotFound)?;
    if !is_pengurus(&u) && !(row.skop == "AWAM" && row.status == "AKTIF") {
        return Err(AppError::Forbidden);
    }
    Ok(Json(row))
}

/// POST /api/dokumen/upload — multipart `file`.
async fn upload_file(
    State(s): State<AppState>,
    me: AuthUser,
    mut multipart: Multipart,
) -> Result<Json<Value>, AppError> {
    gate(&s).await?;
    me.require(perms::URUS)?;

    let mut file_name: Option<String> = None;
    let mut bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("multipart rosak: {e}")))?
    {
        let name = field.name().unwrap_or("").to_string();
        if name == "file" {
            file_name = field
                .file_name()
                .map(|s| s.to_string())
                .filter(|s| !s.is_empty());
            let data = field
                .bytes()
                .await
                .map_err(|e| AppError::BadRequest(format!("fail: {e}")))?;
            bytes = Some(data.to_vec());
        }
    }

    let original = file_name.unwrap_or_else(|| "fail.bin".into());
    let data = bytes.ok_or_else(|| AppError::BadRequest("fail wajib".into()))?;
    let stored = uploads::save_dokumen_file(&original, &data)
        .await
        .map_err(AppError::BadRequest)?;

    Ok(Json(json!({
        "value": stored,
        "nama": uploads::display_name(&stored),
        "url": format!("/api/dokumen/fail/{stored}"),
    })))
}

/// GET /api/dokumen/fail/:nama — muat turun (auth + skop).
async fn download_file(
    State(s): State<AppState>,
    u: AuthUser,
    Path(nama): Path<String>,
) -> Result<Response, AppError> {
    gate(&s).await?;
    if !boleh_baca(&u) {
        return Err(AppError::Forbidden);
    }
    uploads::validate_stored_name(&nama).map_err(AppError::BadRequest)?;

    // Pastikan fail dirujuk oleh sekurang-kurangnya satu rekod yang boleh dibaca.
    let awam_only = !is_pengurus(&u);
    let scope = samara_core::services::jabatan_scope::ScopeParams::resolve(&u, is_pengurus(&u));
    let (own, oid, unit, jab) = samara_core::services::jabatan_scope::scope_binds(&scope);
    let url_path = format!("/api/dokumen/fail/{nama}");
    let allowed: Option<(i32,)> = sqlx::query_as(
        r#"SELECT 1 FROM dokumen
           WHERE (fail_nama = $1 OR fail_url = $2)
             AND (
               (skop = 'AWAM' AND status = 'AKTIF')
               OR (
                 NOT $3
                 AND (
                   (NOT $4 AND NOT $6)
                   OR ($4 AND created_by = $5)
                   OR ($6 AND EXISTS (
                     SELECT 1 FROM users cu WHERE cu.id = created_by
                       AND NULLIF(BTRIM(cu.jabatan), '') = $7))
                 )
               )
             )
           LIMIT 1"#,
    )
    .bind(&nama)
    .bind(&url_path)
    .bind(awam_only)
    .bind(own)
    .bind(oid)
    .bind(unit)
    .bind(jab.as_deref())
    .fetch_optional(&s.db)
    .await?;
    if allowed.is_none() {
        // Fail sudah dikait ke rekod di luar skop → tolak (jangan bypass skop jabatan).
        let referenced: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM dokumen WHERE fail_nama = $1 OR fail_url = $2)",
        )
        .bind(&nama)
        .bind(&url_path)
        .fetch_one(&s.db)
        .await?;
        if referenced {
            return Err(AppError::NotFound);
        }
        // Orphan (baru dimuat naik, belum dikait) — pengurus sahaja.
        if !is_pengurus(&u) {
            return Err(AppError::NotFound);
        }
    }

    let path = uploads::dokumen_absolute_path(&nama).map_err(AppError::BadRequest)?;
    let data = tokio::fs::read(&path)
        .await
        .map_err(|_| AppError::NotFound)?;
    let disp = uploads::display_name(&nama);
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!(
            "attachment; filename=\"{}\"",
            disp.replace('"', "")
        ))
        .unwrap_or_else(|_| HeaderValue::from_static("attachment")),
    );
    Ok((StatusCode::OK, headers, Body::from(data)).into_response())
}

async fn create(
    State(s): State<AppState>,
    me: AuthUser,
    ctx: ClientCtx,
    Json(p): Json<CreateBody>,
) -> Result<(StatusCode, Json<Rekod>), AppError> {
    gate(&s).await?;
    me.require(perms::URUS)?;
    let tajuk = clean(&p.tajuk);
    if tajuk.len() < 2 {
        return Err(AppError::BadRequest("Tajuk terlalu pendek.".into()));
    }
    let skop = p
        .skop
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("DALAMAN");
    validate_skop(skop)?;
    let status = p
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("DRAF");
    validate_status(status)?;

    let (fail_nama, fail_url) =
        resolve_fail_fields(p.fail_nama.as_deref(), p.fail_url.as_deref())?;

    let row: Rekod = sqlx::query_as(
        r#"INSERT INTO dokumen (tajuk, keterangan, fail_nama, fail_url, skop, status, created_by)
           VALUES ($1,$2,$3,$4,$5,$6,$7)
           RETURNING id, tajuk, keterangan, fail_nama, fail_url, skop, status, created_by, created_at, updated_at"#,
    )
    .bind(&tajuk)
    .bind(p.keterangan.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(fail_nama.as_deref())
    .bind(fail_url.as_deref())
    .bind(skop).bind(status).bind(me.id)
    .fetch_one(&s.db).await?;

    audit_admin(
        &s,
        &me,
        &ctx,
        "CREATE",
        AUDIT_MOD,
        &format!("dokumen/{}", row.id),
        &format!("Tambah dokumen: {}", row.tajuk),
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
    me.require(perms::URUS)?;
    if let Some(ref sk) = p.skop {
        validate_skop(sk.trim())?;
    }
    if let Some(ref st) = p.status {
        validate_status(st.trim())?;
    }
    let tajuk = p.tajuk.as_deref().map(clean).filter(|s| !s.is_empty());

    let prev: Option<(Option<String>, Option<String>)> =
        sqlx::query_as("SELECT fail_nama, fail_url FROM dokumen WHERE id = $1")
            .bind(id)
            .fetch_optional(&s.db)
            .await?;
    let Some((old_nama, old_url)) = prev else {
        return Err(AppError::NotFound);
    };

    let fail_touch = p.fail_nama.is_some() || p.fail_url.is_some();
    let (fail_nama, fail_url) = if fail_touch {
        resolve_fail_fields(p.fail_nama.as_deref(), p.fail_url.as_deref())?
    } else {
        (None, None)
    };

    let row: Option<Rekod> = sqlx::query_as(
        r#"UPDATE dokumen SET
             tajuk = COALESCE($2, tajuk),
             keterangan = COALESCE($3, keterangan),
             fail_nama = CASE WHEN $8 THEN $4 ELSE fail_nama END,
             fail_url = CASE WHEN $8 THEN $5 ELSE fail_url END,
             skop = COALESCE($6, skop),
             status = COALESCE($7, status),
             updated_at = NOW()
           WHERE id = $1
           RETURNING id, tajuk, keterangan, fail_nama, fail_url, skop, status, created_by, created_at, updated_at"#,
    )
    .bind(id).bind(tajuk.as_deref())
    .bind(p.keterangan.as_deref().map(str::trim))
    .bind(fail_nama.as_deref())
    .bind(fail_url.as_deref())
    .bind(p.skop.as_deref().map(str::trim))
    .bind(p.status.as_deref().map(str::trim))
    .bind(fail_touch)
    .fetch_optional(&s.db).await?;

    let row = row.ok_or(AppError::NotFound)?;

    if fail_touch {
        let old_stored = stored_from_row(old_nama.as_deref(), old_url.as_deref());
        let new_stored = stored_from_row(row.fail_nama.as_deref(), row.fail_url.as_deref());
        if let Some(old) = old_stored {
            if new_stored.as_deref() != Some(old.as_str()) {
                uploads::delete_dokumen_stored(&old).await;
            }
        }
    }

    audit_admin(
        &s,
        &me,
        &ctx,
        "UPDATE",
        AUDIT_MOD,
        &format!("dokumen/{id}"),
        &format!("Kemaskini dokumen: {}", row.tajuk),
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
    me.require(perms::URUS)?;
    let prev: Option<(String, Option<String>, Option<String>)> =
        sqlx::query_as("SELECT tajuk, fail_nama, fail_url FROM dokumen WHERE id = $1")
            .bind(id)
            .fetch_optional(&s.db)
            .await?;
    let Some((tajuk, fail_nama, fail_url)) = prev else {
        return Err(AppError::NotFound);
    };
    sqlx::query("DELETE FROM dokumen WHERE id = $1")
        .bind(id)
        .execute(&s.db)
        .await?;
    if let Some(stored) = stored_from_row(fail_nama.as_deref(), fail_url.as_deref()) {
        uploads::delete_dokumen_stored(&stored).await;
    }
    audit_admin(
        &s,
        &me,
        &ctx,
        "DELETE",
        AUDIT_MOD,
        &format!("dokumen/{id}"),
        &format!("Padam dokumen: {tajuk}"),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

const PAGE: &str = include_str!("../templates/dokumen.html");
