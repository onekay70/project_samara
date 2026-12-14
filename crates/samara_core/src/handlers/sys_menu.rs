use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::Html,
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    app::html_page,
    error::AppError,
    middleware::{audit_admin, ClientCtx, SuperAdmin, SuperAdminPage},
    models::Paged,
    services::validation::validate_url,
    state::AppState,
};

// =====================================================================
//  Struct
// =====================================================================
#[derive(Debug, Clone, FromRow, Serialize)]
pub struct SysMenuRow {
    pub id: Uuid,
    pub title: String,
    pub url: String,
    pub icon: Option<String>,
    pub parent_id: Option<Uuid>,
    pub role_permissions: Vec<String>,
    pub sort_order: i32,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateMenuPayload {
    pub title: String,
    pub url: String,
    pub icon: Option<String>,
    pub parent_id: Option<Uuid>,
    pub role_permissions: Vec<String>,
    pub sort_order: Option<i32>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateMenuPayload {
    pub title: Option<String>,
    pub url: Option<String>,
    pub icon: Option<String>,
    pub parent_id: Option<Uuid>,
    pub role_permissions: Option<Vec<String>>,
    pub sort_order: Option<i32>,
    pub is_active: Option<bool>,
}

// =====================================================================
//  Halaman HTML
// =====================================================================
pub async fn page(State(s): State<AppState>, SuperAdminPage(_): SuperAdminPage) -> Html<String> {
    html_page(include_str!("../../templates/sys_menu.html"), &s.app_name)
}

// =====================================================================
//  GET /api/admin/menus — senarai semua menu
// =====================================================================
fn d_page() -> i64 {
    1
}
fn d_pp() -> i64 {
    5
}

#[derive(Debug, Deserialize)]
pub struct MenuListQuery {
    #[serde(default = "d_page")]
    pub page: i64,
    #[serde(default = "d_pp")]
    pub per_page: i64,
    pub q: Option<String>,
}

pub async fn list_menu(
    State(state): State<AppState>,
    SuperAdmin(_): SuperAdmin,
    Query(q): Query<MenuListQuery>,
) -> Result<Json<Paged<SysMenuRow>>, AppError> {
    let page = q.page.max(1);
    let pp = q.per_page.clamp(1, 50);
    let off = (page - 1) * pp;
    let srch = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());

    let (total,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM sys_menus
         WHERE ($1::text IS NULL OR title ILIKE '%'||$1||'%' OR url ILIKE '%'||$1||'%')",
    )
    .bind(srch)
    .fetch_one(&state.db)
    .await?;

    let data: Vec<SysMenuRow> = sqlx::query_as(
        r#"SELECT id, title, url, icon, parent_id,
                  role_permissions AS role_permissions,
                  sort_order, is_active, created_at
           FROM sys_menus
           WHERE ($1::text IS NULL OR title ILIKE '%'||$1||'%' OR url ILIKE '%'||$1||'%')
           ORDER BY sort_order ASC, title ASC
           LIMIT $2 OFFSET $3"#,
    )
    .bind(srch)
    .bind(pp)
    .bind(off)
    .fetch_all(&state.db)
    .await?;

    let total_pages = ((total as f64) / (pp as f64)).ceil() as i64;
    Ok(Json(Paged {
        data,
        total,
        page,
        per_page: pp,
        total_pages,
    }))
}

// =====================================================================
//  POST /api/admin/menus — cipta menu
// =====================================================================
pub async fn create_menu(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Json(p): Json<CreateMenuPayload>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let title = p.title.trim();
    let url = p.url.trim();

    if title.len() < 2 {
        return Err(AppError::BadRequest("Tajuk terlalu pendek.".into()));
    }
    let url = validate_url(url)?;
    let url = url.as_str();
    let roles = crate::services::validate_roles(&state.db, &p.role_permissions).await?;

    let row: SysMenuRow = sqlx::query_as(
        r#"INSERT INTO sys_menus
              (title, url, icon, parent_id, role_permissions, sort_order, is_active)
           VALUES ($1, $2, $3, $4, $5::text[], $6, $7)
           RETURNING id, title, url, icon, parent_id,
                     role_permissions AS role_permissions,
                     sort_order, is_active, created_at"#,
    )
    .bind(title)
    .bind(url)
    .bind(p.icon.as_deref())
    .bind(p.parent_id)
    .bind(&roles)
    .bind(p.sort_order.unwrap_or(0))
    .bind(p.is_active.unwrap_or(true))
    .fetch_one(&state.db)
    .await?;

    audit_admin(
        &state,
        &me,
        &ctx,
        "CREATE",
        "MENU",
        &format!("sys_menus/{}", row.id),
        &format!("Tambah menu: {} → {}", row.title, row.url),
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "status": "ok", "menu": row })),
    ))
}

// =====================================================================
//  PATCH /api/admin/menus/:id — kemaskini menu
// =====================================================================
pub async fn update_menu(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdateMenuPayload>,
) -> Result<Json<Value>, AppError> {
    // Validasi URL kalau dihantar
    let url = match p.url.as_deref() {
        Some(u) => Some(validate_url(u)?),
        None => None,
    };

    // Validasi role_permissions kalau dihantar
    let roles = match p.role_permissions.as_ref() {
        Some(r) => Some(crate::services::validate_roles(&state.db, r).await?),
        None => None,
    };

    // Halang parent_id = self (cycle)
    if p.parent_id == Some(id) {
        return Err(AppError::BadRequest(
            "Menu tidak boleh jadi parent kepada dirinya.".into(),
        ));
    }

    let row: SysMenuRow = sqlx::query_as(
        r#"UPDATE sys_menus SET
              title            = COALESCE($1, title),
              url              = COALESCE($2, url),
              icon             = COALESCE($3, icon),
              parent_id        = $4,
              role_permissions = COALESCE($5::text[], role_permissions),
              sort_order       = COALESCE($6, sort_order),
              is_active        = COALESCE($7, is_active)
           WHERE id = $8
           RETURNING id, title, url, icon, parent_id,
                     role_permissions AS role_permissions,
                     sort_order, is_active, created_at"#,
    )
    .bind(p.title.as_deref())
    .bind(url.as_deref())
    .bind(p.icon.as_deref())
    .bind(p.parent_id) // NOTE: null = jadikan top-level
    .bind(roles.as_ref())
    .bind(p.sort_order)
    .bind(p.is_active)
    .bind(id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;

    audit_admin(
        &state,
        &me,
        &ctx,
        "UPDATE",
        "MENU",
        &format!("sys_menus/{id}"),
        &format!("Kemaskini menu: {} → {}", row.title, row.url),
    )
    .await;
    Ok(Json(json!({ "status": "ok", "menu": row })))
}

// =====================================================================
//  DELETE /api/admin/menus/:id
// =====================================================================
pub async fn delete_menu(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, AppError> {
    let res = sqlx::query("DELETE FROM sys_menus WHERE id = $1")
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
        "MENU",
        &format!("sys_menus/{id}"),
        "Padam menu",
    )
    .await;
    Ok(Json(json!({ "status": "ok" })))
}
