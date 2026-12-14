//! Wizard Module Registry — Super Admin cipta modul CRUD dari spek JSON (tanpa CLI).

use axum::{extract::State, response::Html, Json};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    app::html_page,
    error::AppError,
    middleware::{audit_admin, ClientCtx, SuperAdmin, SuperAdminPage},
    models::perms,
    services::{
        module_presets,
        module_registry::{
            generate_migration_sql, perm_lihat, perm_urus, post_scaffold_checklist, table_name_for,
            validate_spec, ModuleJsonSpec,
        },
    },
    state::AppState,
};

const PAGE: &str = include_str!("../../templates/module_wizard.html");

/// GET /admin/module-wizard
pub async fn page(State(s): State<AppState>, SuperAdminPage(_): SuperAdminPage) -> Html<String> {
    html_page(PAGE, &s.app_name)
}

/// GET /api/admin/module-wizard/presets — template modul siap-pakai.
pub async fn presets(SuperAdmin(me): SuperAdmin) -> Result<Json<Value>, AppError> {
    me.require(perms::MODUL_URUS)?;
    Ok(Json(module_presets::list_json()))
}

#[derive(Debug, Deserialize)]
pub struct CreateFromPreset {
    pub preset_id: String,
    /// Override kod (opsyen); jika kosong guna kod preset.
    pub kod: Option<String>,
    pub nama: Option<String>,
}

/// POST /api/admin/module-wizard/create-from-preset — one-click dari template.
pub async fn create_from_preset(
    State(s): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Json(body): Json<CreateFromPreset>,
) -> Result<Json<Value>, AppError> {
    me.require(perms::MODUL_URUS)?;
    let mut spec =
        module_presets::get_validated(body.preset_id.trim()).map_err(AppError::BadRequest)?;
    if let Some(kod) = body.kod.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        spec.kod = kod.to_string();
    }
    if let Some(nama) = body
        .nama
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        spec.nama = nama.to_string();
    }
    // Semula validate selepas override kod/nama.
    let spec = validate_spec(spec).map_err(AppError::BadRequest)?;
    create_inner(&s, &me, &ctx, spec).await
}

/// POST /api/admin/module-wizard/preview — sahkan spek + pulangkan DDL (tidak laksana).
pub async fn preview(
    SuperAdmin(me): SuperAdmin,
    Json(raw): Json<ModuleJsonSpec>,
) -> Result<Json<Value>, AppError> {
    me.require(perms::MODUL_URUS)?;
    let spec = validate_spec(raw).map_err(AppError::BadRequest)?;
    let sql = generate_migration_sql(&spec).map_err(AppError::BadRequest)?;
    Ok(Json(json!({
        "kod": spec.kod,
        "nama": spec.nama,
        "table_name": table_name_for(&spec.kod),
        "menu_url": format!("/registry/{}", spec.kod),
        "perm_lihat": perm_lihat(&spec.kod),
        "perm_urus": perm_urus(&spec.kod),
        "fields": spec.fields,
        "roles": spec.roles,
        "sql": sql,
    })))
}

/// POST /api/admin/module-wizard/create — laksana DDL + daftar modul (runtime, tanpa tulis fail).
pub async fn create(
    State(s): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Json(raw): Json<ModuleJsonSpec>,
) -> Result<Json<Value>, AppError> {
    me.require(perms::MODUL_URUS)?;
    let spec = validate_spec(raw).map_err(AppError::BadRequest)?;
    create_inner(&s, &me, &ctx, spec).await
}

async fn create_inner(
    s: &AppState,
    me: &crate::middleware::AuthUser,
    ctx: &ClientCtx,
    spec: ModuleJsonSpec,
) -> Result<Json<Value>, AppError> {
    let exists: Option<(String,)> = sqlx::query_as("SELECT kod FROM app_modules WHERE kod = $1")
        .bind(&spec.kod)
        .fetch_optional(&s.db)
        .await?;
    if exists.is_some() {
        return Err(AppError::BadRequest(format!(
            "Modul `{}` sudah wujud. Guna kod lain atau urus di /admin/modules.",
            spec.kod
        )));
    }

    let sql = generate_migration_sql(&spec).map_err(AppError::BadRequest)?;
    sqlx::raw_sql(&sql)
        .execute(&s.db)
        .await
        .map_err(|e| AppError::Internal(format!("gagal laksana DDL modul: {e}")))?;

    s.modules.set(&spec.kod, true);

    audit_admin(
        s,
        me,
        ctx,
        "CREATE",
        "SYSTEM",
        &format!("module_registry/{}", spec.kod),
        &format!("Wizard cipta modul registry `{}`", spec.kod),
    )
    .await;

    let checklist = post_scaffold_checklist(&s.db, &spec.kod).await;

    Ok(Json(json!({
        "status": "ok",
        "kod": spec.kod,
        "nama": spec.nama,
        "table_name": table_name_for(&spec.kod),
        "menu_url": format!("/registry/{}", spec.kod),
        "ui_url": format!("/registry/{}", spec.kod),
        "print_url": format!("/registry/{}/cetak", spec.kod),
        "export_url": format!("/api/registry/{}/export.csv", spec.kod),
        "letter_hint": format!("/registry/{}/surat/{{id}}?print=1", spec.kod),
        "perm_lihat": perm_lihat(&spec.kod),
        "perm_urus": perm_urus(&spec.kod),
        "checklist": checklist,
        "mesej": "Modul dicipta. Semak checklist; muat semula sidebar jika menu belum nampak.",
    })))
}

/// GET /api/admin/module-wizard/:kod/checklist
pub async fn checklist(
    State(s): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    axum::extract::Path(kod): axum::extract::Path<String>,
) -> Result<Json<Value>, AppError> {
    me.require(perms::MODUL_URUS)?;
    let kod = kod.trim().to_ascii_lowercase();
    Ok(Json(post_scaffold_checklist(&s.db, &kod).await))
}
