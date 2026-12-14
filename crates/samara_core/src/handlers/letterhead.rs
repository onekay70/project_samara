//! Admin letterhead surat rasmi (+ override per unit).

use axum::{
    extract::{Query, State},
    response::Html,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    app::html_page,
    error::AppError,
    middleware::{audit_admin, AuthUser, ClientCtx, SuperAdmin, SuperAdminPage},
    models::{OrgLetterhead, UpdateOrgLetterhead},
    services::letterhead::{self, to_public_json},
    state::AppState,
};

const PAGE: &str = include_str!("../../templates/letterhead_admin.html");

/// GET /admin/letterhead
pub async fn page(State(s): State<AppState>, SuperAdminPage(_): SuperAdminPage) -> Html<String> {
    html_page(PAGE, &s.app_name)
}

/// GET /api/admin/letterhead — lalai + senarai override unit.
pub async fn admin_get(
    State(s): State<AppState>,
    SuperAdmin(_): SuperAdmin,
) -> Result<Json<Value>, AppError> {
    let base = letterhead::load(&s.db).await?;
    let units = letterhead::list_unit_overrides(&s.db).await?;
    Ok(Json(json!({
        "default": base,
        "units": units,
    })))
}

fn validate_prefix(prefix: &str) -> Result<(), AppError> {
    if prefix.len() > 32 {
        return Err(AppError::BadRequest(
            "rujukan_prefix maksimum 32 aksara.".into(),
        ));
    }
    if !prefix
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(AppError::BadRequest(
            "rujukan_prefix: huruf/digit/-/_ sahaja.".into(),
        ));
    }
    Ok(())
}

/// PATCH /api/admin/letterhead
pub async fn admin_update(
    State(s): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Json(p): Json<UpdateOrgLetterhead>,
) -> Result<Json<Value>, AppError> {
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
        validate_prefix(pre)?;
    }

    let untuk = p
        .untuk_jabatan
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(unit_nama) = untuk {
        crate::handlers::jabatan::validate_jabatan_nama(&s.db, Some(unit_nama)).await?;
        let base = letterhead::load(&s.db).await?;
        let org = org_name.unwrap_or(base.org_name.as_str());
        let jab = jabatan.unwrap_or(unit_nama);
        let al = alamat.unwrap_or(base.alamat.as_str());
        let pref = prefix.as_deref().unwrap_or(base.rujukan_prefix.as_str());
        let sg = sign.unwrap_or(base.sign_label.as_str());
        sqlx::query(
            r#"INSERT INTO org_letterhead_unit
                 (jabatan_nama, org_name, jabatan, alamat, rujukan_prefix, sign_label, updated_at)
               VALUES ($1,$2,$3,$4,$5,$6, NOW())
               ON CONFLICT (jabatan_nama) DO UPDATE SET
                 org_name = EXCLUDED.org_name,
                 jabatan = EXCLUDED.jabatan,
                 alamat = EXCLUDED.alamat,
                 rujukan_prefix = EXCLUDED.rujukan_prefix,
                 sign_label = EXCLUDED.sign_label,
                 updated_at = NOW()"#,
        )
        .bind(unit_nama)
        .bind(org)
        .bind(jab)
        .bind(al)
        .bind(pref)
        .bind(sg)
        .execute(&s.db)
        .await?;
        audit_admin(
            &s,
            &me,
            &ctx,
            "UPDATE",
            "SYSTEM",
            &format!("org_letterhead_unit/{unit_nama}"),
            "Kemaskini letterhead unit",
        )
        .await;
        let lh = letterhead::load_for_jabatan(&s.db, Some(unit_nama)).await?;
        return Ok(Json(
            json!({ "status": "ok", "unit": unit_nama, "letterhead": lh }),
        ));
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

    Ok(Json(json!({ "status": "ok", "default": row })))
}

#[derive(Debug, Deserialize)]
pub struct LetterheadQuery {
    pub jabatan: Option<String>,
}

/// GET /api/letterhead — ikut ?jabatan= atau jabatan pengguna.
pub async fn public_get(
    State(s): State<AppState>,
    u: AuthUser,
    Query(q): Query<LetterheadQuery>,
) -> Result<Json<Value>, AppError> {
    let j = q
        .jabatan
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            u.jabatan
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        });
    let lh = letterhead::load_for_jabatan(&s.db, j).await?;
    Ok(Json(to_public_json(&lh, &s.app_name)))
}
