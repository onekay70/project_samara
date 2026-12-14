//! Pengurusan modul aplikasi (Super Admin): senarai + enable/disable.

use axum::{
    extract::{Path, State},
    response::Html,
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::FromRow;

use crate::{
    app::html_page,
    error::AppError,
    middleware::{audit_admin, ClientCtx, SuperAdmin, SuperAdminPage},
    models::perms,
    state::AppState,
};

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct ModuleRow {
    pub kod: String,
    pub nama: String,
    pub keterangan: String,
    pub is_enabled: bool,
    pub sort_order: i32,
    pub menu_title: Option<String>,
    pub menu_url: Option<String>,
    pub menu_icon: Option<String>,
    pub role_permissions: Vec<String>,
    pub updated_at: DateTime<Utc>,
}

pub async fn page(State(s): State<AppState>, SuperAdminPage(_): SuperAdminPage) -> Html<String> {
    html_page(include_str!("../../templates/modules.html"), &s.app_name)
}

pub async fn list(
    State(state): State<AppState>,
    SuperAdmin(_): SuperAdmin,
) -> Result<Json<Vec<ModuleRow>>, AppError> {
    let rows: Vec<ModuleRow> = sqlx::query_as(
        r#"SELECT kod, nama, keterangan, is_enabled, sort_order,
                  menu_title, menu_url, menu_icon, role_permissions, updated_at
           FROM app_modules ORDER BY sort_order, nama"#,
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Debug, Deserialize)]
pub struct SetEnabled {
    pub is_enabled: bool,
}

pub async fn set_enabled(
    State(state): State<AppState>,
    admin: SuperAdmin,
    ctx: ClientCtx,
    Path(kod): Path<String>,
    Json(p): Json<SetEnabled>,
) -> Result<Json<Value>, AppError> {
    admin.0.require(perms::MODUL_URUS)?;
    let row: Option<ModuleRow> = sqlx::query_as(
        r#"UPDATE app_modules SET is_enabled = $2, updated_at = NOW()
           WHERE kod = $1
           RETURNING kod, nama, keterangan, is_enabled, sort_order,
                     menu_title, menu_url, menu_icon, role_permissions, updated_at"#,
    )
    .bind(&kod)
    .bind(p.is_enabled)
    .fetch_optional(&state.db)
    .await?;

    let Some(row) = row else {
        return Err(AppError::NotFound);
    };

    state.modules.set(&kod, p.is_enabled);

    if let Some(url) = row.menu_url.as_deref() {
        sqlx::query("UPDATE sys_menus SET is_active = $2 WHERE url = $1")
            .bind(url)
            .bind(p.is_enabled)
            .execute(&state.db)
            .await?;
    }

    let aksi = if p.is_enabled {
        "aktifkan"
    } else {
        "nyahaktifkan"
    };
    audit_admin(
        &state,
        &admin.0,
        &ctx,
        "UPDATE",
        "MODULE",
        &format!("app_modules/{kod}"),
        &format!("Modul {aksi}: {} ({kod})", row.nama),
    )
    .await;

    Ok(Json(json!({ "ok": true, "modul": row })))
}
