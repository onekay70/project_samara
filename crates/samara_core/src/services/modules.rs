//! Daftar modul aplikasi: sync ke DB, bendera runtime, gate route, sync menu.

use std::{collections::HashMap, sync::Arc};

use sqlx::PgPool;
use tokio::sync::RwLock;

use crate::{error::AppError, state::AppState};

/// Spesifikasi modul yang didaftarkan dari kod (boot).
#[derive(Debug, Clone)]
pub struct ModuleSpec {
    pub kod:         &'static str,
    pub nama:        &'static str,
    pub keterangan:  &'static str,
    pub sort_order:  i32,
    pub menu_title:  Option<&'static str>,
    pub menu_url:    Option<&'static str>,
    pub menu_icon:   Option<&'static str>,
    /// Kod peranan yang boleh nampak menu.
    pub roles:       &'static [&'static str],
}

/// Bendera enable/disable dalam memori (dikemas kini bila admin toggle).
#[derive(Clone, Default)]
pub struct ModuleFlags {
    inner: Arc<RwLock<HashMap<String, bool>>>,
}

impl ModuleFlags {
    pub fn empty() -> Self { Self::default() }

    pub async fn from_db(db: &PgPool) -> Result<Self, sqlx::Error> {
        let rows: Vec<(String, bool)> =
            sqlx::query_as("SELECT kod, is_enabled FROM app_modules")
                .fetch_all(db).await?;
        let mut map = HashMap::new();
        for (k, v) in rows { map.insert(k, v); }
        Ok(Self { inner: Arc::new(RwLock::new(map)) })
    }

    /// Modul yang tidak didaftarkan dianggap aktif (tiada gate).
    pub fn is_enabled(&self, kod: &str) -> bool {
        self.inner
            .try_read()
            .ok()
            .and_then(|g| g.get(kod).copied())
            .unwrap_or(true)
    }

    pub async fn set(&self, kod: &str, enabled: bool) {
        self.inner.write().await.insert(kod.to_owned(), enabled);
    }
}

/// Upsert spesifikasi modul + sync menu sidebar. Memulangkan bendera runtime.
pub async fn register(db: &PgPool, specs: &[ModuleSpec]) -> Result<ModuleFlags, sqlx::Error> {
    for s in specs {
        let roles: Vec<String> = s.roles.iter().map(|r| (*r).to_owned()).collect();
        sqlx::query(
            r#"INSERT INTO app_modules
                 (kod, nama, keterangan, sort_order, menu_title, menu_url, menu_icon,
                  role_permissions, is_enabled, updated_at)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8, TRUE, NOW())
               ON CONFLICT (kod) DO UPDATE SET
                 nama             = EXCLUDED.nama,
                 keterangan       = EXCLUDED.keterangan,
                 sort_order       = EXCLUDED.sort_order,
                 menu_title       = EXCLUDED.menu_title,
                 menu_url         = EXCLUDED.menu_url,
                 menu_icon        = EXCLUDED.menu_icon,
                 role_permissions = EXCLUDED.role_permissions,
                 updated_at       = NOW()"#,
        )
        .bind(s.kod).bind(s.nama).bind(s.keterangan).bind(s.sort_order)
        .bind(s.menu_title).bind(s.menu_url).bind(s.menu_icon)
        .bind(&roles)
        .execute(db).await?;

        if let (Some(title), Some(url)) = (s.menu_title, s.menu_url) {
            let enabled: bool = sqlx::query_scalar(
                "SELECT is_enabled FROM app_modules WHERE kod = $1")
                .bind(s.kod).fetch_one(db).await?;
            let icon = s.menu_icon.unwrap_or("📦");
            sqlx::query(
                r#"INSERT INTO sys_menus (title, url, icon, role_permissions, sort_order, is_active)
                   SELECT $1, $2, $3, $4, $5, $6
                   WHERE NOT EXISTS (SELECT 1 FROM sys_menus WHERE url = $2)"#,
            )
            .bind(title).bind(url).bind(icon).bind(&roles).bind(s.sort_order).bind(enabled)
            .execute(db).await?;
            sqlx::query(
                r#"UPDATE sys_menus SET
                     title = $1, icon = $3, role_permissions = $4,
                     sort_order = $5, is_active = $6
                   WHERE url = $2"#,
            )
            .bind(title).bind(url).bind(icon).bind(&roles).bind(s.sort_order).bind(enabled)
            .execute(db).await?;
        }
    }
    ModuleFlags::from_db(db).await
}

/// Semak status modul; `NotFound` jika dinyahaktifkan.
pub fn ensure_enabled(state: &AppState, kod: &str) -> Result<(), AppError> {
    if state.modules.is_enabled(kod) { Ok(()) } else { Err(AppError::NotFound) }
}
