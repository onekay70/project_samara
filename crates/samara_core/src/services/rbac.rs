use std::collections::HashMap;

use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    error::AppError,
    models::{perms, MenuNode},
};

/// Peranan pengguna (kod), tertinggi (tahap) dahulu.
pub async fn get_user_roles(db: &PgPool, user_id: Uuid) -> Result<Vec<String>, AppError> {
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT ur.role_kod::text FROM user_roles ur JOIN roles r ON r.kod = ur.role_kod
          WHERE ur.user_id = $1 ORDER BY r.tahap DESC, ur.role_kod",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(r,)| r).collect())
}

/// Sahkan senarai kod peranan daripada klien: tidak kosong, tiada pendua, semuanya wujud.
pub async fn validate_roles(db: &PgPool, roles: &[String]) -> Result<Vec<String>, AppError> {
    if roles.is_empty() {
        return Err(AppError::BadRequest(
            "Pilih sekurang-kurangnya 1 peranan.".into(),
        ));
    }
    let mut uniq: Vec<String> = Vec::with_capacity(roles.len());
    for r in roles {
        let r = r.trim().to_owned();
        if !uniq.contains(&r) {
            uniq.push(r);
        }
    }
    let found: Vec<(String,)> = sqlx::query_as("SELECT kod::text FROM roles WHERE kod = ANY($1)")
        .bind(&uniq)
        .fetch_all(db)
        .await?;
    if let Some(bad) = uniq.iter().find(|r| !found.iter().any(|(k,)| k == *r)) {
        return Err(AppError::BadRequest(format!("Peranan tidak sah: {bad}")));
    }
    Ok(uniq)
}

/// Adakah gabungan peranan ini memberi kebenaran `perm` (atau `*`)?
pub async fn roles_grant(db: &PgPool, roles: &[String], perm: &str) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM roles
                        WHERE kod = ANY($1) AND ($2 = ANY(kebenaran) OR $3 = ANY(kebenaran)))",
    )
    .bind(roles)
    .bind(perm)
    .bind(perms::SEMUA)
    .fetch_one(db)
    .await?)
}

/// Bina pohon menu berdasarkan:
/// - `user_roles` — role user
/// - `active_role` — jika Some, filter KETAT kepada `role_permissions` role itu
///   (walaupun Super Admin `*`) supaya sidebar tak bercampur
/// - jika None + user ada `*` → semua menu aktif (mod "Semua / sokongan")
/// - jika None tanpa `*` → UNION menu role pengguna
pub async fn build_menu_tree(
    db: &PgPool,
    user_roles: &[String],
    active_role: Option<&str>,
) -> Result<Vec<MenuNode>, AppError> {
    if user_roles.is_empty() {
        return Ok(vec![]);
    }

    let user_has_star: bool = sqlx::query_scalar(
        r#"SELECT EXISTS(
             SELECT 1 FROM roles
              WHERE kod = ANY($1::text[]) AND '*' = ANY(kebenaran)
           )"#,
    )
    .bind(user_roles)
    .fetch_one(db)
    .await?;

    // active_role: milik user ATAU preview oleh Super Admin (*)
    let role_strs: Vec<String> = match active_role {
        Some(r) => {
            let owned = user_roles.iter().any(|x| x == r);
            if !owned && !user_has_star {
                return Err(AppError::Forbidden);
            }
            vec![r.to_owned()]
        }
        None => user_roles.to_vec(),
    };

    // Filter ketat bila paparan peranan dipilih — elak dump semua menu kerana `*`.
    let dump_all = active_role.is_none() && user_has_star;

    let rows: Vec<MenuRowRaw> = if dump_all {
        sqlx::query_as(
            r#"SELECT id, title, url, icon, parent_id
               FROM sys_menus
               WHERE is_active = TRUE
               ORDER BY sort_order ASC, title ASC"#,
        )
        .fetch_all(db)
        .await?
    } else {
        sqlx::query_as(
            r#"SELECT id, title, url, icon, parent_id
               FROM sys_menus
               WHERE is_active = TRUE
                 AND role_permissions && $1::text[]
               ORDER BY sort_order ASC, title ASC"#,
        )
        .bind(&role_strs)
        .fetch_all(db)
        .await?
    };

    // Kumpulkan anak mengikut parent (O(n)) — susunan `ORDER BY` dikekalkan
    let mut by_parent: HashMap<Option<Uuid>, Vec<&MenuRowRaw>> = HashMap::new();
    for r in &rows {
        by_parent.entry(r.parent_id).or_default().push(r);
    }
    Ok(build_tree(&by_parent, None))
}

#[derive(Debug, sqlx::FromRow)]
struct MenuRowRaw {
    id: Uuid,
    title: String,
    url: String,
    icon: Option<String>,
    parent_id: Option<Uuid>,
}

fn build_tree(
    by_parent: &HashMap<Option<Uuid>, Vec<&MenuRowRaw>>,
    parent: Option<Uuid>,
) -> Vec<MenuNode> {
    by_parent.get(&parent).map_or_else(Vec::new, |kids| {
        kids.iter()
            .map(|r| MenuNode {
                id: r.id,
                title: r.title.clone(),
                url: r.url.clone(),
                icon: r.icon.clone(),
                children: build_tree(by_parent, Some(r.id)),
            })
            // Sembunyikan kumpulan induk tanpa anak yang nampak untuk peranan ini
            .filter(|n| {
                !n.children.is_empty() || !crate::services::modules::is_menu_group_url(&n.url)
            })
            .collect()
    })
}
