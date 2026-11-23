use axum::{
    extract::{Query, State},
    Json,
};
use serde::Deserialize;

use crate::{
    error::AppError,
    middleware::AuthUser,
    models::MenuNode,
    services::build_menu_tree,
    state::AppState,
};

#[derive(Debug, Deserialize)]
pub struct MenuQuery {
    /// Opsional — kalau ada, filter menu kepada role ini sahaja
    pub active_role: Option<String>,
}

/// GET /api/menus/me?active_role=SUPER_ADMIN
pub async fn my_menu(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<MenuQuery>,
) -> Result<Json<MenuResponse>, AppError> {
    // Roles terkini (dibaca dari DB oleh extractor AuthUser)
    let roles = user.roles.clone();

    // Bilangan menu aktif bagi setiap role — SATU query (bukan N+1)
    let counts: Vec<(String, i64)> = sqlx::query_as(
        "SELECT r, COUNT(*)
         FROM sys_menus m, unnest(m.role_permissions) AS r
         WHERE m.is_active = TRUE
         GROUP BY r",
    ).fetch_all(&state.db).await?;
    let labels: Vec<(String, String)> = sqlx::query_as("SELECT kod::text, label FROM roles")
        .fetch_all(&state.db).await?;

    let roles_with_count: Vec<RoleOption> = roles.iter().map(|r| RoleOption {
        kod:        r.clone(),
        label:      labels.iter().find(|(k, _)| k == r).map_or_else(|| r.clone(), |(_, l)| l.clone()),
        menu_count: counts.iter().find(|(k, _)| k == r).map_or(0, |(_, n)| *n),
    }).collect();

    // Role aktif mesti salah satu role pengguna itu sendiri
    let active_role = q.active_role.as_deref().filter(|s| !s.is_empty());
    if let Some(a) = active_role {
        if !roles.iter().any(|r| r == a) {
            return Err(AppError::BadRequest("Role tidak sah.".into()));
        }
    }

    let tree = build_menu_tree(&state.db, &roles, active_role).await?;
    Ok(Json(MenuResponse {
        menus:       roles_with_count,
        active_role: active_role.map(str::to_owned),
        tree,
    }))
}

#[derive(Debug, serde::Serialize)]
pub struct MenuResponse {
    /// Semua role user boleh — untuk papar role switcher
    pub menus:       Vec<RoleOption>,
    /// Role aktif semasa (kalau ada)
    pub active_role: Option<String>,
    /// Pohon menu
    pub tree:        Vec<MenuNode>,
}

#[derive(Debug, serde::Serialize)]
pub struct RoleOption {
    pub kod:        String,
    pub label:      String,
    pub menu_count: i64,
}