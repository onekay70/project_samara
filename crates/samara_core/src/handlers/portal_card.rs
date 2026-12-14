use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::Html,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    app::html_page,
    error::AppError,
    middleware::{audit_admin, ClientCtx, SuperAdmin, SuperAdminPage},
    models::{CreatePortalCard, Paged, PortalCardView, UpdatePortalCard},
    services::validation::validate_url,
    state::AppState,
};

// Public
pub async fn public_list(
    State(state): State<AppState>,
) -> Result<Json<Vec<PortalCardView>>, AppError> {
    let rows: Vec<PortalCardView> = sqlx::query_as(
        r#"SELECT id, title, description, icon, link_url, layout_order, is_active, created_at
           FROM portal_cards WHERE is_active = TRUE
           ORDER BY layout_order ASC, created_at ASC"#,
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows))
}

// Admin
pub async fn admin_page(
    State(s): State<AppState>,
    SuperAdminPage(_): SuperAdminPage,
) -> Html<String> {
    html_page(
        include_str!("../../templates/portal_cards_admin.html"),
        &s.app_name,
    )
}

fn d_page() -> i64 {
    1
}
fn d_pp() -> i64 {
    5
}

#[derive(Debug, Deserialize)]
pub struct CardListQuery {
    #[serde(default = "d_page")]
    pub page: i64,
    #[serde(default = "d_pp")]
    pub per_page: i64,
    pub q: Option<String>,
}

pub async fn admin_list(
    State(state): State<AppState>,
    SuperAdmin(_): SuperAdmin,
    Query(q): Query<CardListQuery>,
) -> Result<Json<Paged<PortalCardView>>, AppError> {
    let page = q.page.max(1);
    let pp = q.per_page.clamp(1, 50);
    let off = (page - 1) * pp;
    let srch = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());

    let (total,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM portal_cards
         WHERE ($1::text IS NULL OR title ILIKE '%'||$1||'%' OR description ILIKE '%'||$1||'%')",
    )
    .bind(srch)
    .fetch_one(&state.db)
    .await?;

    let data: Vec<PortalCardView> = sqlx::query_as(
        r#"SELECT id, title, description, icon, link_url, layout_order, is_active, created_at
           FROM portal_cards
           WHERE ($1::text IS NULL OR title ILIKE '%'||$1||'%' OR description ILIKE '%'||$1||'%')
           ORDER BY layout_order ASC, created_at ASC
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

pub async fn create_card(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Json(p): Json<CreatePortalCard>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let title = p.title.trim();
    let desc = p.description.trim();
    if title.is_empty() || desc.is_empty() {
        return Err(AppError::BadRequest("Tajuk & keterangan wajib.".into()));
    }
    let link = match p
        .link_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(u) => Some(validate_url(u)?),
        None => None,
    };

    let row: PortalCardView = sqlx::query_as(
        r#"INSERT INTO portal_cards
              (title, description, icon, link_url, layout_order, is_active)
           VALUES ($1, $2, $3, $4, $5, $6)
           RETURNING id, title, description, icon, link_url, layout_order, is_active, created_at"#,
    )
    .bind(title)
    .bind(desc)
    .bind(p.icon.as_deref().unwrap_or("📌"))
    .bind(link.as_deref())
    .bind(p.layout_order.unwrap_or(0))
    .bind(p.is_active.unwrap_or(true))
    .fetch_one(&state.db)
    .await?;

    audit_admin(
        &state,
        &me,
        &ctx,
        "CREATE",
        "PORTAL",
        &format!("portal_cards/{}", row.id),
        &format!("Tambah kad portal: {}", row.title),
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "status": "ok", "card": row })),
    ))
}

pub async fn update_card(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdatePortalCard>,
) -> Result<Json<Value>, AppError> {
    let link = match p
        .link_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(u) => Some(validate_url(u)?),
        None => None,
    };
    let row: PortalCardView = sqlx::query_as(
        r#"UPDATE portal_cards SET
              title        = COALESCE($1, title),
              description  = COALESCE($2, description),
              icon         = COALESCE($3, icon),
              link_url     = COALESCE($4, link_url),
              layout_order = COALESCE($5, layout_order),
              is_active    = COALESCE($6, is_active),
              updated_at   = NOW()
           WHERE id = $7
           RETURNING id, title, description, icon, link_url, layout_order, is_active, created_at"#,
    )
    .bind(p.title.as_deref())
    .bind(p.description.as_deref())
    .bind(p.icon.as_deref())
    .bind(link.as_deref())
    .bind(p.layout_order)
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
        "PORTAL",
        &format!("portal_cards/{id}"),
        &format!("Kemaskini kad portal: {}", row.title),
    )
    .await;
    Ok(Json(json!({ "status": "ok", "card": row })))
}

pub async fn delete_card(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, AppError> {
    let res = sqlx::query("DELETE FROM portal_cards WHERE id = $1")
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
        "PORTAL",
        &format!("portal_cards/{id}"),
        "Padam kad portal",
    )
    .await;
    Ok(Json(json!({ "status": "ok" })))
}
