//! Admin letterhead surat rasmi.

use axum::{Json, extract::State, response::Html};
use serde_json::Value;

use crate::{
    app::html_page,
    error::AppError,
    middleware::{ClientCtx, SuperAdmin, SuperAdminPage, audit_admin},
    models::{OrgLetterhead, UpdateOrgLetterhead},
    services::letterhead::{self, to_public_json},
    state::AppState,
};

const PAGE: &str = include_str!("../../templates/letterhead_admin.html");

/// GET /admin/letterhead
pub async fn page(State(s): State<AppState>, SuperAdminPage(_): SuperAdminPage) -> Html<String> {
    html_page(PAGE, &s.app_name)
}

/// GET /api/admin/letterhead
pub async fn admin_get(
    State(s): State<AppState>,
    SuperAdmin(_): SuperAdmin,
) -> Result<Json<OrgLetterhead>, AppError> {
    Ok(Json(letterhead::load(&s.db).await?))
}

/// PATCH /api/admin/letterhead
pub async fn admin_update(
    State(s): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Json(p): Json<UpdateOrgLetterhead>,
) -> Result<Json<OrgLetterhead>, AppError> {
    let org_name = p.org_name.as_deref().map(str::trim);
    let jabatan = p.jabatan.as_deref().map(str::trim);
    let alamat = p.alamat.as_deref().map(str::trim);
    let prefix = p
        .rujukan_prefix
        .as_deref()
        .map(str::trim)
        .map(|s| s.to_ascii_uppercase());
    let sign = p.sign_label.as_deref().map(str::trim);

    if let Some(ref pre) = prefix {
        if pre.len() > 32 {
            return Err(AppError::BadRequest(
                "rujukan_prefix maksimum 32 aksara.".into(),
            ));
        }
        if !pre
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(AppError::BadRequest(
                "rujukan_prefix: huruf/digit/-/_ sahaja.".into(),
            ));
        }
    }

    let row: OrgLetterhead = sqlx::query_as(
        r#"UPDATE org_letterhead SET
             org_name = COALESCE($1, org_name),
             jabatan = COALESCE($2, jabatan),
             alamat = COALESCE($3, alamat),
             rujukan_prefix = COALESCE($4, rujukan_prefix),
             sign_label = COALESCE($5, sign_label),
             updated_at = NOW()
           WHERE id = 1
           RETURNING id, org_name, jabatan, alamat, rujukan_prefix, sign_label, updated_at"#,
    )
    .bind(org_name)
    .bind(jabatan)
    .bind(alamat)
    .bind(prefix.as_deref())
    .bind(sign)
    .fetch_one(&s.db)
    .await?;

    audit_admin(
        &s,
        &me,
        &ctx,
        "UPDATE",
        "SYSTEM",
        "org_letterhead/1",
        "Kemaskini letterhead surat",
    )
    .await;

    Ok(Json(row))
}

/// GET /api/letterhead — untuk halaman surat (pengguna log masuk).
pub async fn public_get(
    State(s): State<AppState>,
    _u: crate::middleware::AuthUser,
) -> Result<Json<Value>, AppError> {
    let lh = letterhead::load(&s.db).await?;
    Ok(Json(to_public_json(&lh, &s.app_name)))
}
