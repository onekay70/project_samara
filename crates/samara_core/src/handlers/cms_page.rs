//! Halaman CMS (SUPER_ADMIN urus; awam baca published).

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
    models::{CmsPage, CmsPagePublic, CreateCmsPage, UpdateCmsPage},
    services::validation::{escape_html, validate_slug},
    state::AppState,
};

const SELECT: &str = r#"
    SELECT id, slug, title, body, meta_description, is_published, show_in_footer,
           sort_order, created_by, created_at, updated_at
    FROM cms_pages
"#;

pub async fn admin_page(
    State(s): State<AppState>,
    SuperAdminPage(_): SuperAdminPage,
) -> Html<String> {
    html_page(
        include_str!("../../templates/cms_pages_admin.html"),
        &s.app_name,
    )
}

/// Halaman awam HTML /halaman/:slug
pub async fn public_page(
    State(s): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Html<String>, AppError> {
    let slug = validate_slug(&slug)?;
    let row: Option<CmsPagePublic> = sqlx::query_as(
        r#"SELECT slug, title, body, meta_description, updated_at
           FROM cms_pages WHERE slug = $1 AND is_published = TRUE"#,
    )
    .bind(&slug)
    .fetch_optional(&s.db)
    .await?;
    let row = row.ok_or(AppError::NotFound)?;

    let meta = row.meta_description.as_deref().unwrap_or(&row.title);
    let body_html = escape_html(&row.body).replace('\n', "<br/>\n");
    let title = escape_html(&row.title);
    let meta_e = escape_html(meta);
    let slug_e = escape_html(&row.slug);

    let page = format!(
        r#"<!DOCTYPE html>
<html lang="ms" data-theme="light">
<head>
<meta charset="UTF-8" />
<meta name="viewport" content="width=device-width, initial-scale=1.0" />
<meta name="description" content="{meta_e}" />
<title>{title} · {app}</title>
<link rel="stylesheet" href="/static/css/theme.css" />
<link rel="stylesheet" href="/static/css/style.css" />
</head>
<body>
<header class="topbar">
  <div class="topbar-inner">
    <div class="brand">
      <div class="brand-mark">PS</div>
      <div>
        <div class="brand-name">{app}</div>
        <div class="brand-sub">Portal Rasmi</div>
      </div>
    </div>
    <nav class="topnav">
      <a href="/">Utama</a>
      <a href="/login">Log Masuk</a>
      <div class="theme-switch"></div>
    </nav>
  </div>
</header>
<main class="container" style="max-width:720px;padding:32px 16px;">
  <p class="meta" style="margin-bottom:8px;"><a href="/">← Portal</a> · /halaman/{slug_e}</p>
  <h1 style="margin-bottom:16px;">{title}</h1>
  <div class="card" style="padding:24px;line-height:1.6;">{body_html}</div>
</main>
<footer class="foot">© {app}</footer>
<script src="/static/js/theme.js"></script>
</body>
</html>"#,
        app = escape_html(&s.app_name),
        meta_e = meta_e,
        title = title,
        slug_e = slug_e,
        body_html = body_html,
    );
    Ok(Html(page))
}

pub async fn public_json(
    State(s): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Json<CmsPagePublic>, AppError> {
    let slug = validate_slug(&slug)?;
    let row: Option<CmsPagePublic> = sqlx::query_as(
        r#"SELECT slug, title, body, meta_description, updated_at
           FROM cms_pages WHERE slug = $1 AND is_published = TRUE"#,
    )
    .bind(&slug)
    .fetch_optional(&s.db)
    .await?;
    Ok(Json(row.ok_or(AppError::NotFound)?))
}

fn d_page() -> i64 {
    1
}
fn d_pp() -> i64 {
    10
}

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    #[serde(default = "d_page")]
    pub page: i64,
    #[serde(default = "d_pp")]
    pub per_page: i64,
    pub q: Option<String>,
}

pub async fn admin_list(
    State(state): State<AppState>,
    SuperAdmin(_): SuperAdmin,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, AppError> {
    let page = q.page.max(1);
    let pp = q.per_page.clamp(1, 50);
    let off = (page - 1) * pp;
    let srch = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());

    let (total,): (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*) FROM cms_pages
           WHERE ($1::text IS NULL OR title ILIKE '%'||$1||'%' OR slug ILIKE '%'||$1||'%')"#,
    )
    .bind(srch)
    .fetch_one(&state.db)
    .await?;

    let data: Vec<CmsPage> = sqlx::query_as(&format!(
        "{SELECT}
         WHERE ($1::text IS NULL OR title ILIKE '%'||$1||'%' OR slug ILIKE '%'||$1||'%')
         ORDER BY sort_order ASC, title ASC
         LIMIT $2 OFFSET $3"
    ))
    .bind(srch)
    .bind(pp)
    .bind(off)
    .fetch_all(&state.db)
    .await?;

    let total_pages = ((total as f64) / (pp as f64)).ceil() as i64;
    Ok(Json(json!({
        "data": data, "total": total, "page": page,
        "per_page": pp, "total_pages": total_pages.max(1),
    })))
}

pub async fn admin_get(
    State(state): State<AppState>,
    SuperAdmin(_): SuperAdmin,
    Path(id): Path<Uuid>,
) -> Result<Json<CmsPage>, AppError> {
    let row: Option<CmsPage> = sqlx::query_as(&format!("{SELECT} WHERE id = $1"))
        .bind(id)
        .fetch_optional(&state.db)
        .await?;
    Ok(Json(row.ok_or(AppError::NotFound)?))
}

pub async fn admin_create(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Json(p): Json<CreateCmsPage>,
) -> Result<(StatusCode, Json<CmsPage>), AppError> {
    let slug = validate_slug(&p.slug)?;
    let title = p.title.trim();
    if title.len() < 2 {
        return Err(AppError::BadRequest("Tajuk terlalu pendek.".into()));
    }
    let body = p.body.as_deref().unwrap_or("").trim();
    let meta = p
        .meta_description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let published = p.is_published.unwrap_or(false);
    let footer = p.show_in_footer.unwrap_or(false);
    let order = p.sort_order.unwrap_or(0);

    let row: CmsPage = sqlx::query_as(
        r#"INSERT INTO cms_pages
             (slug, title, body, meta_description, is_published, show_in_footer, sort_order, created_by)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
           RETURNING id, slug, title, body, meta_description, is_published, show_in_footer,
                     sort_order, created_by, created_at, updated_at"#,
    )
    .bind(&slug).bind(title).bind(body).bind(meta)
    .bind(published).bind(footer).bind(order).bind(me.id)
    .fetch_one(&state.db).await
    .map_err(|e| {
        if let sqlx::Error::Database(ref db) = e {
            if db.constraint() == Some("uq_cms_pages_slug") {
                return AppError::BadRequest("Slug sudah digunakan.".into());
            }
        }
        AppError::from(e)
    })?;

    audit_admin(
        &state,
        &me,
        &ctx,
        "CREATE",
        "CMS",
        &format!("cms_pages/{}", row.id),
        &format!("Cipta halaman /halaman/{}", row.slug),
    )
    .await;
    Ok((StatusCode::CREATED, Json(row)))
}

pub async fn admin_update(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdateCmsPage>,
) -> Result<Json<CmsPage>, AppError> {
    let slug = match p.slug.as_deref() {
        Some(s) => Some(validate_slug(s)?),
        None => None,
    };
    let title = p.title.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let body = p.body.as_deref();
    let meta = p.meta_description.as_deref().map(str::trim);

    let row: Option<CmsPage> = sqlx::query_as(
        r#"UPDATE cms_pages SET
             slug             = COALESCE($2, slug),
             title            = COALESCE($3, title),
             body             = COALESCE($4, body),
             meta_description = CASE WHEN $5::bool THEN $6 ELSE meta_description END,
             is_published     = COALESCE($7, is_published),
             show_in_footer   = COALESCE($8, show_in_footer),
             sort_order       = COALESCE($9, sort_order),
             updated_at       = NOW()
           WHERE id = $1
           RETURNING id, slug, title, body, meta_description, is_published, show_in_footer,
                     sort_order, created_by, created_at, updated_at"#,
    )
    .bind(id)
    .bind(slug.as_deref())
    .bind(title)
    .bind(body)
    .bind(p.meta_description.is_some())
    .bind(meta.filter(|s| !s.is_empty()))
    .bind(p.is_published)
    .bind(p.show_in_footer)
    .bind(p.sort_order)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(ref db) = e {
            if db.constraint() == Some("uq_cms_pages_slug") {
                return AppError::BadRequest("Slug sudah digunakan.".into());
            }
        }
        AppError::from(e)
    })?;

    let row = row.ok_or(AppError::NotFound)?;
    audit_admin(
        &state,
        &me,
        &ctx,
        "UPDATE",
        "CMS",
        &format!("cms_pages/{id}"),
        &format!("Kemaskini halaman /halaman/{}", row.slug),
    )
    .await;
    Ok(Json(row))
}

pub async fn admin_delete(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let prev: Option<(String,)> = sqlx::query_as("SELECT slug FROM cms_pages WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.db)
        .await?;
    let Some((slug,)) = prev else {
        return Err(AppError::NotFound);
    };
    sqlx::query("DELETE FROM cms_pages WHERE id = $1")
        .bind(id)
        .execute(&state.db)
        .await?;
    audit_admin(
        &state,
        &me,
        &ctx,
        "DELETE",
        "CMS",
        &format!("cms_pages/{id}"),
        &format!("Padam halaman /halaman/{slug}"),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}
