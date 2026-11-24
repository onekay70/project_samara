//! Aduan / permintaan — awam hantar, pegawai urus/semak.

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

pub const KOD: &str = "aduan";

pub mod perms {
    pub const LIHAT:  &str = "aduan.lihat";
    pub const URUS:   &str = "aduan.urus";
    pub const HANTAR: &str = "aduan.hantar";
}

const KATEGORI: &[&str] = &["ASET", "PERKHIDMATAN", "LAIN"];
const STATUSES: &[&str] = &["BARU", "SEDANG_DIPROSES", "SELESAI", "DITOLAK"];
const AUDIT_MOD: &str = "ADUAN";

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Rekod {
    pub id: Uuid,
    pub tajuk: String,
    pub perihal: String,
    pub kategori: String,
    pub status: String,
    pub balasan: Option<String>,
    pub created_by: Uuid,
    pub diurus_oleh: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    #[serde(default = "d_page")] pub page: i64,
    #[serde(default = "d_pp")] pub per_page: i64,
    pub q: Option<String>,
    pub status: Option<String>,
}
fn d_page() -> i64 { 1 }
fn d_pp() -> i64 { 10 }

#[derive(Debug, Deserialize)]
pub struct CreateBody {
    pub tajuk: String,
    pub perihal: String,
    pub kategori: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateBody {
    pub tajuk: Option<String>,
    pub perihal: Option<String>,
    pub kategori: Option<String>,
    pub status: Option<String>,
    pub balasan: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/aduan", get(page))
        .route("/api/aduan", get(list).post(create))
        .route("/api/aduan/:id", get(get_one).patch(update).delete(delete))
}

fn clean(s: &str) -> String { s.trim().to_owned() }
fn validate_kategori(s: &str) -> Result<(), AppError> {
    if KATEGORI.contains(&s) { Ok(()) } else { Err(AppError::BadRequest("Kategori tidak sah.".into())) }
}
fn validate_status(s: &str) -> Result<(), AppError> {
    if STATUSES.contains(&s) { Ok(()) } else { Err(AppError::BadRequest("Status tidak sah.".into())) }
}
async fn gate(s: &AppState) -> Result<(), AppError> { modules::ensure_enabled(s, KOD) }

fn boleh_baca(u: &AuthUser) -> bool {
    u.can(perms::LIHAT) || u.can(perms::URUS) || u.can(perms::HANTAR) || u.is_super()
}
fn is_pengurus(u: &AuthUser) -> bool { u.can(perms::URUS) || u.is_super() }

async fn page(State(s): State<AppState>, PageUser(_): PageUser) -> Result<Html<String>, AppError> {
    gate(&s).await?;
    Ok(html_page(PAGE, &s.app_name))
}

async fn list(State(s): State<AppState>, u: AuthUser, Query(q): Query<ListQuery>) -> Result<Json<Value>, AppError> {
    gate(&s).await?;
    if !boleh_baca(&u) { return Err(AppError::Forbidden); }
    let page = q.page.max(1);
    let pp = q.per_page.clamp(1, 50);
    let offset = (page - 1) * pp;
    let needle = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let status = q.status.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if let Some(st) = status { validate_status(st)?; }
    let own_only = !is_pengurus(&u);
    let owner = if own_only { Some(u.id) } else { None };

    let (total,): (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*) FROM aduan
           WHERE ($1::text IS NULL OR tajuk ILIKE '%'||$1||'%' OR perihal ILIKE '%'||$1||'%')
             AND ($2::text IS NULL OR status = $2)
             AND ($3::uuid IS NULL OR created_by = $3)"#,
    ).bind(needle).bind(status).bind(owner).fetch_one(&s.db).await?;

    let rows: Vec<Rekod> = sqlx::query_as(
        r#"SELECT id, tajuk, perihal, kategori, status, balasan, created_by, diurus_oleh, created_at, updated_at
           FROM aduan
           WHERE ($1::text IS NULL OR tajuk ILIKE '%'||$1||'%' OR perihal ILIKE '%'||$1||'%')
             AND ($2::text IS NULL OR status = $2)
             AND ($3::uuid IS NULL OR created_by = $3)
           ORDER BY created_at DESC LIMIT $4 OFFSET $5"#,
    ).bind(needle).bind(status).bind(owner).bind(pp).bind(offset).fetch_all(&s.db).await?;

    let pages = ((total as f64) / (pp as f64)).ceil() as i64;
    Ok(Json(json!({
        "data": rows, "page": page, "per_page": pp, "total": total, "total_pages": pages.max(1),
        "boleh_urus": is_pengurus(&u),
    })))
}

async fn get_one(State(s): State<AppState>, u: AuthUser, Path(id): Path<Uuid>) -> Result<Json<Rekod>, AppError> {
    gate(&s).await?;
    if !boleh_baca(&u) { return Err(AppError::Forbidden); }
    let row: Option<Rekod> = sqlx::query_as(
        "SELECT id, tajuk, perihal, kategori, status, balasan, created_by, diurus_oleh, created_at, updated_at FROM aduan WHERE id = $1",
    ).bind(id).fetch_optional(&s.db).await?;
    let row = row.ok_or(AppError::NotFound)?;
    if !is_pengurus(&u) && row.created_by != u.id { return Err(AppError::Forbidden); }
    Ok(Json(row))
}

async fn create(
    State(s): State<AppState>, me: AuthUser, ctx: ClientCtx, Json(p): Json<CreateBody>,
) -> Result<(StatusCode, Json<Rekod>), AppError> {
    gate(&s).await?;
    if !(me.can(perms::HANTAR) || me.can(perms::URUS) || me.is_super()) {
        return Err(AppError::Forbidden);
    }
    let tajuk = clean(&p.tajuk);
    let perihal = clean(&p.perihal);
    if tajuk.len() < 2 || perihal.len() < 2 {
        return Err(AppError::BadRequest("Tajuk dan perihal wajib.".into()));
    }
    let kategori = p.kategori.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("LAIN");
    validate_kategori(kategori)?;

    let row: Rekod = sqlx::query_as(
        r#"INSERT INTO aduan (tajuk, perihal, kategori, status, created_by)
           VALUES ($1,$2,$3,'BARU',$4)
           RETURNING id, tajuk, perihal, kategori, status, balasan, created_by, diurus_oleh, created_at, updated_at"#,
    )
    .bind(&tajuk).bind(&perihal).bind(kategori).bind(me.id)
    .fetch_one(&s.db).await?;

    audit_admin(&s, &me, &ctx, "CREATE", AUDIT_MOD, &format!("aduan/{}", row.id), &format!("Aduan baharu: {}", row.tajuk)).await;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn update(
    State(s): State<AppState>, me: AuthUser, ctx: ClientCtx, Path(id): Path<Uuid>, Json(p): Json<UpdateBody>,
) -> Result<Json<Rekod>, AppError> {
    gate(&s).await?;
    let cur: Option<Rekod> = sqlx::query_as(
        "SELECT id, tajuk, perihal, kategori, status, balasan, created_by, diurus_oleh, created_at, updated_at FROM aduan WHERE id = $1",
    ).bind(id).fetch_optional(&s.db).await?;
    let cur = cur.ok_or(AppError::NotFound)?;

    if is_pengurus(&me) {
        if let Some(ref st) = p.status { validate_status(st.trim())?; }
        if let Some(ref k) = p.kategori { validate_kategori(k.trim())?; }
        let tajuk = p.tajuk.as_deref().map(clean).filter(|s| !s.is_empty());
        let perihal = p.perihal.as_deref().map(clean).filter(|s| !s.is_empty());
        let row: Rekod = sqlx::query_as(
            r#"UPDATE aduan SET
                 tajuk = COALESCE($2, tajuk),
                 perihal = COALESCE($3, perihal),
                 kategori = COALESCE($4, kategori),
                 status = COALESCE($5, status),
                 balasan = COALESCE($6, balasan),
                 diurus_oleh = $7,
                 updated_at = NOW()
               WHERE id = $1
               RETURNING id, tajuk, perihal, kategori, status, balasan, created_by, diurus_oleh, created_at, updated_at"#,
        )
        .bind(id).bind(tajuk.as_deref()).bind(perihal.as_deref())
        .bind(p.kategori.as_deref().map(str::trim))
        .bind(p.status.as_deref().map(str::trim))
        .bind(p.balasan.as_deref().map(str::trim))
        .bind(me.id)
        .fetch_one(&s.db).await?;
        audit_admin(&s, &me, &ctx, "UPDATE", AUDIT_MOD, &format!("aduan/{id}"), &format!("Urus aduan: {} ({})", row.tajuk, row.status)).await;
        return Ok(Json(row));
    }

    // Pemohon: edit sendiri hanya bila BARU
    if cur.created_by != me.id || cur.status != "BARU" {
        return Err(AppError::Forbidden);
    }
    if !(me.can(perms::HANTAR) || me.can(perms::LIHAT)) {
        return Err(AppError::Forbidden);
    }
    let tajuk = p.tajuk.as_deref().map(clean).filter(|s| !s.is_empty());
    let perihal = p.perihal.as_deref().map(clean).filter(|s| !s.is_empty());
    if let Some(ref k) = p.kategori { validate_kategori(k.trim())?; }
    let row: Rekod = sqlx::query_as(
        r#"UPDATE aduan SET
             tajuk = COALESCE($2, tajuk),
             perihal = COALESCE($3, perihal),
             kategori = COALESCE($4, kategori),
             updated_at = NOW()
           WHERE id = $1
           RETURNING id, tajuk, perihal, kategori, status, balasan, created_by, diurus_oleh, created_at, updated_at"#,
    )
    .bind(id).bind(tajuk.as_deref()).bind(perihal.as_deref())
    .bind(p.kategori.as_deref().map(str::trim))
    .fetch_one(&s.db).await?;
    audit_admin(&s, &me, &ctx, "UPDATE", AUDIT_MOD, &format!("aduan/{id}"), &format!("Kemaskini aduan sendiri: {}", row.tajuk)).await;
    Ok(Json(row))
}

async fn delete(
    State(s): State<AppState>, me: AuthUser, ctx: ClientCtx, Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    gate(&s).await?;
    let cur: Option<(Uuid, String, String)> = sqlx::query_as(
        "SELECT created_by, tajuk, status FROM aduan WHERE id = $1",
    ).bind(id).fetch_optional(&s.db).await?;
    let Some((owner, tajuk, status)) = cur else { return Err(AppError::NotFound); };

    if is_pengurus(&me) {
        sqlx::query("DELETE FROM aduan WHERE id = $1").bind(id).execute(&s.db).await?;
        audit_admin(&s, &me, &ctx, "DELETE", AUDIT_MOD, &format!("aduan/{id}"), &format!("Padam aduan: {tajuk}")).await;
        return Ok(StatusCode::NO_CONTENT);
    }
    if owner != me.id || status != "BARU" {
        return Err(AppError::Forbidden);
    }
    sqlx::query("DELETE FROM aduan WHERE id = $1").bind(id).execute(&s.db).await?;
    audit_admin(&s, &me, &ctx, "DELETE", AUDIT_MOD, &format!("aduan/{id}"), &format!("Batalkan aduan: {tajuk}")).await;
    Ok(StatusCode::NO_CONTENT)
}

const PAGE: &str = include_str!("../templates/aduan.html");
