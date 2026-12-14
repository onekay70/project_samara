use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::Html,
    Json,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    app::html_page,
    error::AppError,
    middleware::{audit_admin, AdminPage, AdminUser, ClientCtx, SuperAdmin},
    models::{
        AnnouncementType, AnnouncementView, CreateAnnouncement, PagedAnnouncements,
        UpdateAnnouncement,
    },
    state::AppState,
};

/// Parse tarikh dalam pelbagai format:
/// - RFC3339:      2025-01-15T14:30:00Z
/// - Naive (local): 2025-01-15T14:30  → dianggap UTC
/// - Naive date:   2025-01-15         → 00:00:00 UTC
fn parse_ends_at(s: Option<&str>) -> Result<Option<DateTime<Utc>>, AppError> {
    let Some(raw) = s.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };

    // Cuba RFC3339 dahulu
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        return Ok(Some(dt.with_timezone(&Utc)));
    }

    // Cuba naive datetime (tanpa timezone)
    if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M:%S") {
        return Ok(Some(dt.and_utc()));
    }
    if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M") {
        return Ok(Some(dt.and_utc()));
    }

    // Cuba naive date sahaja
    if let Ok(d) = chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d") {
        return Ok(Some(d.and_hms_opt(0, 0, 0).unwrap().and_utc()));
    }

    Err(AppError::BadRequest(format!(
        "Format tarikh tidak sah: '{raw}'. Guna format YYYY-MM-DDTHH:MM."
    )))
}

// ---------------------------------------------------------------------
//  PUBLIC  — GET /api/announcements/active
// ---------------------------------------------------------------------
pub async fn active_list(
    State(state): State<AppState>,
) -> Result<Json<Vec<AnnouncementView>>, AppError> {
    let rows: Vec<AnnouncementView> = sqlx::query_as(
        r#"SELECT id, title, content, type, is_active, starts_at, ends_at, created_at
           FROM announcements
           WHERE is_active = TRUE
             AND starts_at <= NOW()
             AND (ends_at IS NULL OR ends_at > NOW())
           ORDER BY created_at DESC
           LIMIT 10"#,
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows))
}

// ---------------------------------------------------------------------
//  Halaman admin
// ---------------------------------------------------------------------
pub async fn pengumuman_page(State(s): State<AppState>, AdminPage(_): AdminPage) -> Html<String> {
    html_page(include_str!("../../templates/pengumuman.html"), &s.app_name)
}

// ---------------------------------------------------------------------
//  GET /api/admin/announcements  (pagination + carian)
// ---------------------------------------------------------------------
fn d_page() -> i64 {
    1
}
fn d_pp() -> i64 {
    5
} // ← 15 → 5

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    #[serde(default = "d_page")]
    pub page: i64,
    #[serde(default = "d_pp")]
    pub per_page: i64,
    pub q: Option<String>,
    pub kind: Option<String>,
}

pub async fn list_announcements(
    State(state): State<AppState>,
    AdminUser(_): AdminUser,
    Query(q): Query<ListQuery>,
) -> Result<Json<PagedAnnouncements>, AppError> {
    let page = q.page.max(1);
    let per_page = q.per_page.clamp(1, 50); // ← 100 → 50
    let offset = (page - 1) * per_page;
    let search = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let kind = q.kind.as_deref().filter(|s| !s.is_empty());

    let (total,): (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*) FROM announcements
           WHERE ($1::text IS NULL OR title ILIKE '%'||$1||'%' OR content ILIKE '%'||$1||'%')
             AND ($2::text IS NULL OR type::text = $2)"#,
    )
    .bind(search)
    .bind(kind)
    .fetch_one(&state.db)
    .await?;

    let data: Vec<AnnouncementView> = sqlx::query_as(
        r#"SELECT id, title, content, type, is_active, starts_at, ends_at, created_at
           FROM announcements
           WHERE ($1::text IS NULL OR title ILIKE '%'||$1||'%' OR content ILIKE '%'||$1||'%')
             AND ($2::text IS NULL OR type::text = $2)
           ORDER BY created_at DESC
           LIMIT $3 OFFSET $4"#,
    )
    .bind(search)
    .bind(kind)
    .bind(per_page)
    .bind(offset)
    .fetch_all(&state.db)
    .await?;

    let total_pages = ((total as f64) / (per_page as f64)).ceil() as i64;
    Ok(Json(PagedAnnouncements {
        data,
        total,
        page,
        per_page,
        total_pages,
    }))
}

// ---------------------------------------------------------------------
//  POST /api/admin/announcements  (Super Admin atau Pegawai)
// ---------------------------------------------------------------------
pub async fn create_announcement(
    State(state): State<AppState>,
    AdminUser(me): AdminUser,
    ctx: ClientCtx,
    Json(p): Json<CreateAnnouncement>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let title = p.title.trim();
    let content = p.content.trim();

    if title.len() < 3 {
        return Err(AppError::BadRequest("Tajuk terlalu pendek.".into()));
    }
    if content.len() < 3 {
        return Err(AppError::BadRequest("Kandungan terlalu pendek.".into()));
    }

    let kind = match p.kind.as_str() {
        "INFO" => AnnouncementType::Info,
        "WARNING" => AnnouncementType::Warning,
        "PROMO" => AnnouncementType::Promo,
        _ => return Err(AppError::BadRequest("Jenis tidak sah.".into())),
    };

    let ends_at = parse_ends_at(p.ends_at.as_deref())?;

    let row: AnnouncementView = sqlx::query_as(
        r#"INSERT INTO announcements (title, content, type, is_active, created_by, ends_at)
           VALUES ($1, $2, $3::announcement_type, TRUE, $4, $5)
           RETURNING id, title, content, type, is_active, starts_at, ends_at, created_at"#,
    )
    .bind(title)
    .bind(content)
    .bind(kind.as_str())
    .bind(me.id)
    .bind(ends_at)
    .fetch_one(&state.db)
    .await?;

    audit_admin(
        &state,
        &me,
        &ctx,
        "CREATE",
        "ANNOUNCEMENT",
        &format!("announcements/{}", row.id),
        &format!("Tambah pengumuman: {}", row.title),
    )
    .await;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "status": "ok",
            "mesej":  "Pengumuman dicipta.",
            "pengumuman": row,
        })),
    ))
}

// ---------------------------------------------------------------------
//  PATCH /api/admin/announcements/:id
// ---------------------------------------------------------------------
pub async fn update_announcement(
    State(state): State<AppState>,
    AdminUser(me): AdminUser,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdateAnnouncement>,
) -> Result<Json<Value>, AppError> {
    if let Some(t) = p.title.as_deref() {
        if t.trim().len() < 3 {
            return Err(AppError::BadRequest("Tajuk terlalu pendek.".into()));
        }
    }
    if let Some(c) = p.content.as_deref() {
        if c.trim().len() < 3 {
            return Err(AppError::BadRequest("Kandungan terlalu pendek.".into()));
        }
    }

    let kind = match p.kind.as_deref() {
        Some("INFO") => Some(AnnouncementType::Info),
        Some("WARNING") => Some(AnnouncementType::Warning),
        Some("PROMO") => Some(AnnouncementType::Promo),
        Some(_) => return Err(AppError::BadRequest("Jenis tidak sah.".into())),
        None => None,
    };

    let ends_at = parse_ends_at(p.ends_at.as_deref())?;

    let row: AnnouncementView = sqlx::query_as(
        r#"UPDATE announcements SET
              title     = COALESCE($1, title),
              content   = COALESCE($2, content),
              type      = COALESCE($3::announcement_type, type),
              is_active = COALESCE($4, is_active),
              ends_at   = COALESCE($5, ends_at),
              updated_at = NOW()
           WHERE id = $6
           RETURNING id, title, content, type, is_active, starts_at, ends_at, created_at"#,
    )
    .bind(p.title.as_deref())
    .bind(p.content.as_deref())
    .bind(kind.map(|k| k.as_str()))
    .bind(p.is_active)
    .bind(ends_at)
    .bind(id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;

    audit_admin(
        &state,
        &me,
        &ctx,
        "UPDATE",
        "ANNOUNCEMENT",
        &format!("announcements/{id}"),
        &format!("Kemaskini pengumuman: {}", row.title),
    )
    .await;
    Ok(Json(json!({ "status": "ok", "pengumuman": row })))
}

// ---------------------------------------------------------------------
//  DELETE /api/admin/announcements/:id
// ---------------------------------------------------------------------
pub async fn delete_announcement(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, AppError> {
    let res = sqlx::query("DELETE FROM announcements WHERE id = $1")
        .bind(id)
        .execute(&state.db)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    audit_admin(
        &state,
        &me,
        &ctx,
        "DELETE",
        "ANNOUNCEMENT",
        &format!("announcements/{id}"),
        "Padam pengumuman",
    )
    .await;
    Ok(Json(json!({ "status": "ok" })))
}
