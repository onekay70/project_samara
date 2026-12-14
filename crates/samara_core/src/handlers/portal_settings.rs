//! Tetapan portal awam + pautan sosial (SUPER_ADMIN).

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Html,
    Json,
};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    app::html_page,
    error::AppError,
    middleware::{audit_admin, ClientCtx, SuperAdmin, SuperAdminPage},
    models::{
        CreateSocialLink, PortalSettings, PortalSocialLink, UpdatePortalSettings, UpdateSocialLink,
    },
    services::validation::validate_url,
    state::AppState,
};

const SELECT_SETTINGS: &str = r#"
    SELECT id, hero_title, hero_sub, meta_description, footer_text,
           contact_email, contact_phone, robots_extra, updated_at
    FROM portal_settings WHERE id = 1
"#;

const SELECT_SOCIAL: &str = r#"
    SELECT id, label, url, icon, sort_order, is_active, created_at, updated_at
    FROM portal_social_links
"#;

pub async fn admin_page(
    State(s): State<AppState>,
    SuperAdminPage(_): SuperAdminPage,
) -> Html<String> {
    html_page(
        include_str!("../../templates/portal_settings_admin.html"),
        &s.app_name,
    )
}

/// GET /api/portal/settings — awam (tetapan + sosial aktif + footer pages)
pub async fn public_bundle(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    let settings: PortalSettings = sqlx::query_as(SELECT_SETTINGS).fetch_one(&state.db).await?;
    let social: Vec<PortalSocialLink> = sqlx::query_as(&format!(
        "{SELECT_SOCIAL} WHERE is_active = TRUE ORDER BY sort_order ASC, created_at ASC"
    ))
    .fetch_all(&state.db)
    .await?;
    let footer_pages: Vec<(String, String)> = sqlx::query_as(
        r#"SELECT slug, title FROM cms_pages
           WHERE is_published = TRUE AND show_in_footer = TRUE
           ORDER BY sort_order ASC, title ASC
           LIMIT 20"#,
    )
    .fetch_all(&state.db)
    .await?;

    Ok(Json(json!({
        "settings": settings,
        "social": social,
        "footer_pages": footer_pages.into_iter().map(|(slug, title)| json!({
            "slug": slug, "title": title, "url": format!("/halaman/{slug}"),
        })).collect::<Vec<_>>(),
    })))
}

pub async fn admin_get_settings(
    State(state): State<AppState>,
    SuperAdmin(_): SuperAdmin,
) -> Result<Json<PortalSettings>, AppError> {
    let row: PortalSettings = sqlx::query_as(SELECT_SETTINGS).fetch_one(&state.db).await?;
    Ok(Json(row))
}

pub async fn admin_update_settings(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Json(p): Json<UpdatePortalSettings>,
) -> Result<Json<PortalSettings>, AppError> {
    let hero_title = p
        .hero_title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let hero_sub = p
        .hero_sub
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let meta = p
        .meta_description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let footer = p
        .footer_text
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let email = p
        .contact_email
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let phone = p
        .contact_phone
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let robots = p
        .robots_extra
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let row: PortalSettings = sqlx::query_as(
        r#"UPDATE portal_settings SET
             hero_title       = COALESCE($1, hero_title),
             hero_sub         = COALESCE($2, hero_sub),
             meta_description = COALESCE($3, meta_description),
             footer_text      = COALESCE($4, footer_text),
             contact_email    = CASE WHEN $5::bool THEN $6 ELSE contact_email END,
             contact_phone    = CASE WHEN $7::bool THEN $8 ELSE contact_phone END,
             robots_extra     = CASE WHEN $9::bool THEN $10 ELSE robots_extra END,
             updated_at       = NOW()
           WHERE id = 1
           RETURNING id, hero_title, hero_sub, meta_description, footer_text,
                     contact_email, contact_phone, robots_extra, updated_at"#,
    )
    .bind(hero_title)
    .bind(hero_sub)
    .bind(meta)
    .bind(footer)
    .bind(p.contact_email.is_some())
    .bind(email)
    .bind(p.contact_phone.is_some())
    .bind(phone)
    .bind(p.robots_extra.is_some())
    .bind(robots)
    .fetch_one(&state.db)
    .await?;

    audit_admin(
        &state,
        &me,
        &ctx,
        "UPDATE",
        "PORTAL",
        "portal_settings/1",
        "Kemaskini tetapan portal",
    )
    .await;
    Ok(Json(row))
}

pub async fn admin_list_social(
    State(state): State<AppState>,
    SuperAdmin(_): SuperAdmin,
) -> Result<Json<Value>, AppError> {
    let rows: Vec<PortalSocialLink> = sqlx::query_as(&format!(
        "{SELECT_SOCIAL} ORDER BY sort_order ASC, created_at ASC"
    ))
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!({ "data": rows })))
}

pub async fn admin_create_social(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Json(p): Json<CreateSocialLink>,
) -> Result<(StatusCode, Json<PortalSocialLink>), AppError> {
    let label = p.label.trim();
    if label.len() < 2 {
        return Err(AppError::BadRequest("Label pautan terlalu pendek.".into()));
    }
    let url = validate_url(&p.url)?;
    let icon = p
        .icon
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("🔗");
    let order = p.sort_order.unwrap_or(0);
    let active = p.is_active.unwrap_or(true);

    let row: PortalSocialLink = sqlx::query_as(
        r#"INSERT INTO portal_social_links (label, url, icon, sort_order, is_active)
           VALUES ($1,$2,$3,$4,$5)
           RETURNING id, label, url, icon, sort_order, is_active, created_at, updated_at"#,
    )
    .bind(label)
    .bind(&url)
    .bind(icon)
    .bind(order)
    .bind(active)
    .fetch_one(&state.db)
    .await?;

    audit_admin(
        &state,
        &me,
        &ctx,
        "CREATE",
        "PORTAL",
        &format!("portal_social/{}", row.id),
        &format!("Tambah pautan sosial {}", row.label),
    )
    .await;
    Ok((StatusCode::CREATED, Json(row)))
}

pub async fn admin_update_social(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdateSocialLink>,
) -> Result<Json<PortalSocialLink>, AppError> {
    let label = p.label.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let url = match p.url.as_deref() {
        Some(u) => Some(validate_url(u)?),
        None => None,
    };
    let icon = p.icon.as_deref().map(str::trim).filter(|s| !s.is_empty());

    let row: Option<PortalSocialLink> = sqlx::query_as(
        r#"UPDATE portal_social_links SET
             label      = COALESCE($2, label),
             url        = COALESCE($3, url),
             icon       = COALESCE($4, icon),
             sort_order = COALESCE($5, sort_order),
             is_active  = COALESCE($6, is_active),
             updated_at = NOW()
           WHERE id = $1
           RETURNING id, label, url, icon, sort_order, is_active, created_at, updated_at"#,
    )
    .bind(id)
    .bind(label)
    .bind(url.as_deref())
    .bind(icon)
    .bind(p.sort_order)
    .bind(p.is_active)
    .fetch_optional(&state.db)
    .await?;

    let row = row.ok_or(AppError::NotFound)?;
    audit_admin(
        &state,
        &me,
        &ctx,
        "UPDATE",
        "PORTAL",
        &format!("portal_social/{id}"),
        &format!("Kemaskini pautan sosial {}", row.label),
    )
    .await;
    Ok(Json(row))
}

pub async fn admin_delete_social(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let prev: Option<(String,)> =
        sqlx::query_as("SELECT label FROM portal_social_links WHERE id = $1")
            .bind(id)
            .fetch_optional(&state.db)
            .await?;
    let Some((label,)) = prev else {
        return Err(AppError::NotFound);
    };
    sqlx::query("DELETE FROM portal_social_links WHERE id = $1")
        .bind(id)
        .execute(&state.db)
        .await?;
    audit_admin(
        &state,
        &me,
        &ctx,
        "DELETE",
        "PORTAL",
        &format!("portal_social/{id}"),
        &format!("Padam pautan sosial {label}"),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}
