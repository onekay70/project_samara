use axum::{
    extract::{Query, State},
    Json,
};
use serde::Deserialize;

use crate::{
    error::AppError,
    middleware::AuthUser,
    models::{perms, MenuNode},
    services::{build_menu_tree, roles_grant},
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
    let roles = user.roles.clone();
    let can_preview = roles_grant(&state.db, &roles, perms::SEMUA).await?;

    let counts: Vec<(String, i64)> = sqlx::query_as(
        "SELECT r, COUNT(*)
         FROM sys_menus m, unnest(m.role_permissions) AS r
         WHERE m.is_active = TRUE
         GROUP BY r",
    )
    .fetch_all(&state.db)
    .await?;

    let labels: Vec<(String, String, i32)> =
        sqlx::query_as("SELECT kod::text, label, tahap FROM roles ORDER BY tahap DESC, kod")
            .fetch_all(&state.db)
            .await?;

    // Super Admin: senarai semua peranan yang ada menu (untuk dropdown paparan).
    // Lain: hanya peranan milik pengguna.
    let roles_with_count: Vec<RoleOption> = if can_preview {
        labels
            .iter()
            .filter_map(|(kod, label, _)| {
                let n = counts.iter().find(|(k, _)| k == kod).map_or(0, |(_, n)| *n);
                if n == 0 {
                    return None;
                }
                Some(RoleOption {
                    kod: kod.clone(),
                    label: label.clone(),
                    menu_count: n,
                })
            })
            .collect()
    } else {
        roles
            .iter()
            .map(|r| RoleOption {
                kod: r.clone(),
                label: labels
                    .iter()
                    .find(|(k, _, _)| k == r)
                    .map_or_else(|| r.clone(), |(_, l, _)| l.clone()),
                menu_count: counts.iter().find(|(k, _)| k == r).map_or(0, |(_, n)| *n),
            })
            .collect()
    };

    let raw = q
        .active_role
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let want_all = matches!(raw, Some("__all__"));

    if let Some(a) = raw.filter(|a| *a != "__all__") {
        let owned = roles.iter().any(|r| r == a);
        let preview_ok = can_preview && roles_with_count.iter().any(|r| r.kod == a);
        if !owned && !preview_ok {
            return Err(AppError::BadRequest("Role tidak sah.".into()));
        }
    }

    // Lalai Super Admin: SUPER_ADMIN sahaja.
    // `__all__` → dump semua menu (mod sokongan).
    let effective: Option<&str> = if want_all && can_preview {
        None
    } else if let Some(a) = raw.filter(|a| *a != "__all__") {
        Some(a)
    } else if can_preview {
        Some("SUPER_ADMIN")
    } else {
        None
    };

    let tree = build_menu_tree(&state.db, &roles, effective).await?;
    Ok(Json(MenuResponse {
        menus: roles_with_count,
        active_role: if want_all && can_preview {
            None
        } else {
            effective.map(str::to_owned)
        },
        default_role: can_preview.then(|| "SUPER_ADMIN".to_owned()),
        can_preview,
        tree,
    }))
}

#[derive(Debug, serde::Serialize)]
pub struct MenuResponse {
    /// Peranan untuk dropdown paparan menu
    pub menus: Vec<RoleOption>,
    /// Role aktif semasa (paparan)
    pub active_role: Option<String>,
    /// Cadangan lalai (Super Admin → SUPER_ADMIN)
    pub default_role: Option<String>,
    /// Boleh pratonton menu peranan lain (kebenaran `*`)
    pub can_preview: bool,
    pub tree: Vec<MenuNode>,
}

#[derive(Debug, serde::Serialize)]
pub struct RoleOption {
    pub kod: String,
    pub label: String,
    pub menu_count: i64,
}
