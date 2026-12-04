//! Wizard Module Registry — Super Admin cipta modul CRUD dari spek JSON (tanpa CLI).

use axum::{extract::State, response::Html, Json};
use serde_json::{json, Value};

use crate::{
    app::html_page,
    error::AppError,
    middleware::{audit_admin, ClientCtx, SuperAdmin, SuperAdminPage},
    models::perms,
    services::module_registry::{
        generate_migration_sql, perm_lihat, perm_urus, table_name_for, validate_spec,
        ModuleJsonSpec,
    },
    state::AppState,
};

const PAGE: &str = include_str!("../../templates/module_wizard.html");

/// GET /admin/module-wizard
pub async fn page(State(s): State<AppState>, SuperAdminPage(_): SuperAdminPage) -> Html<String> {
    html_page(PAGE, &s.app_name)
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
        &s,
        &me,
        &ctx,
        "CREATE",
        "SYSTEM",
        &format!("module_registry/{}", spec.kod),
        &format!("Wizard cipta modul registry `{}`", spec.kod),
    )
    .await;

    Ok(Json(json!({
        "status": "ok",
        "kod": spec.kod,
        "nama": spec.nama,
        "table_name": table_name_for(&spec.kod),
        "menu_url": format!("/registry/{}", spec.kod),
        "ui_url": format!("/registry/{}", spec.kod),
        "perm_lihat": perm_lihat(&spec.kod),
        "perm_urus": perm_urus(&spec.kod),
        "mesej": "Modul dicipta. Sidebar/menu mungkin perlu muat semula; kebenaran lihat/urus ditambah pada peranan dipilih.",
    })))
}
