//! Skop unit/jabatan (Fasa N / Q) — Super bypass; tiada jabatan → rekod sendiri.

use sqlx::{Postgres, QueryBuilder};
use uuid::Uuid;

use crate::{error::AppError, middleware::AuthUser};

/// Jabatan aktor (dipangkas); `None` = tiada unit.
pub fn actor_jabatan(u: &AuthUser) -> Option<String> {
    u.jabatan
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Parameter skop untuk SQL mentah (`$owner` / `$jabatan`).
/// - Super: kedua-dua `None` → tiada penapis
/// - Staff (pengurus/lihat unit): jabatan seunit, atau sendiri jika tiada jabatan
/// - Own-only (awam): `owner = self`
#[derive(Debug, Clone)]
pub struct ScopeParams {
    pub owner_id: Option<Uuid>,
    pub jabatan: Option<String>,
}

impl ScopeParams {
    /// `staff_sees_unit` = pegawai/pengurus yang sebelum ini nampak semua.
    pub fn resolve(u: &AuthUser, staff_sees_unit: bool) -> Self {
        if u.is_super() {
            return Self {
                owner_id: None,
                jabatan: None,
            };
        }
        if staff_sees_unit {
            match actor_jabatan(u) {
                Some(j) => Self {
                    owner_id: None,
                    jabatan: Some(j),
                },
                None => Self {
                    owner_id: Some(u.id),
                    jabatan: None,
                },
            }
        } else {
            Self {
                owner_id: Some(u.id),
                jabatan: None,
            }
        }
    }
}

/// Fragmen SQL (AND …) untuk lajur `created_by`.
/// Empat bind bermula `start_idx`:
/// 1. `own_only: bool`  2. `owner_id: Option<Uuid>`
/// 3. `unit_filter: bool`  4. `jabatan: Option<&str>`
pub fn sql_and_created_by(start_idx: u32) -> String {
    sql_and_created_by_col("created_by", start_idx)
}

pub fn sql_and_created_by_col(col: &str, start_idx: u32) -> String {
    let o = start_idx;
    let oid = start_idx + 1;
    let u = start_idx + 2;
    let j = start_idx + 3;
    format!(
        " AND ((NOT ${o} AND NOT ${u}) OR (${o} AND {col} = ${oid}) OR (${u} AND EXISTS (SELECT 1 FROM users cu WHERE cu.id = {col} AND NULLIF(BTRIM(cu.jabatan), '') = ${j})))"
    )
}

/// Bind empat nilai skop (urut sama seperti [`sql_and_created_by`]).
pub fn scope_binds(scope: &ScopeParams) -> (bool, Option<Uuid>, bool, Option<String>) {
    (
        scope.owner_id.is_some(),
        scope.owner_id,
        scope.jabatan.is_some(),
        scope.jabatan.clone(),
    )
}

/// Semak akses satu rekod (selepas fetch).
pub fn assert_record_access(
    u: &AuthUser,
    created_by: Uuid,
    creator_jabatan: Option<&str>,
    staff_sees_unit: bool,
) -> Result<(), AppError> {
    if u.is_super() {
        return Ok(());
    }
    if !staff_sees_unit {
        return if created_by == u.id {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        };
    }
    match actor_jabatan(u) {
        None => {
            if created_by == u.id {
                Ok(())
            } else {
                Err(AppError::Forbidden)
            }
        }
        Some(j) => {
            let cj = creator_jabatan.map(str::trim).filter(|s| !s.is_empty());
            if cj == Some(j.as_str()) {
                Ok(())
            } else if created_by == u.id {
                // pencipta sendiri walaupun jabatan pencipta kosong/berbeza
                Ok(())
            } else {
                Err(AppError::Forbidden)
            }
        }
    }
}

/// Muat jabatan pencipta (untuk assert).
pub async fn creator_jabatan(
    db: &sqlx::PgPool,
    created_by: Uuid,
) -> Result<Option<String>, AppError> {
    let j: Option<Option<String>> =
        sqlx::query_scalar("SELECT NULLIF(BTRIM(jabatan), '') FROM users WHERE id = $1")
            .bind(created_by)
            .fetch_optional(db)
            .await?;
    Ok(j.flatten())
}

/// QueryBuilder: Super bypass; tiada jabatan → `created_by = self`; ada → seunit.
pub fn push_jabatan_scope(qb: &mut QueryBuilder<'_, Postgres>, u: &AuthUser) {
    if u.is_super() {
        return;
    }
    match actor_jabatan(u) {
        None => {
            qb.push(" AND created_by = ");
            qb.push_bind(u.id);
        }
        Some(j) => {
            qb.push(
                " AND EXISTS (SELECT 1 FROM users cu WHERE cu.id = created_by \
                 AND NULLIF(BTRIM(cu.jabatan), '') = ",
            );
            qb.push_bind(j);
            qb.push(")");
        }
    }
}

/// Penapis `?jabatan=` — Super sahaja.
pub fn push_filter_jabatan(
    qb: &mut QueryBuilder<'_, Postgres>,
    u: &AuthUser,
    jabatan: Option<&str>,
) {
    if !u.is_super() {
        return;
    }
    let Some(j) = jabatan.map(str::trim).filter(|s| !s.is_empty()) else {
        return;
    };
    qb.push(
        " AND EXISTS (SELECT 1 FROM users cu WHERE cu.id = created_by \
         AND NULLIF(BTRIM(cu.jabatan), '') = ",
    );
    qb.push_bind(j.to_string());
    qb.push(")");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::middleware::AuthUser;

    fn user(id: Uuid, jabatan: Option<&str>, super_admin: bool) -> AuthUser {
        AuthUser {
            id,
            nama_penuh: "U".into(),
            role: if super_admin {
                "SUPER_ADMIN".into()
            } else {
                "PEGAWAI".into()
            },
            jabatan: jabatan.map(str::to_string),
            roles: if super_admin {
                vec!["SUPER_ADMIN".into()]
            } else {
                vec!["PEGAWAI".into()]
            },
            permissions: if super_admin {
                vec!["*".into()]
            } else {
                vec!["x.urus".into()]
            },
        }
    }

    #[test]
    fn resolve_super_open() {
        let u = user(Uuid::nil(), Some("Unit A"), true);
        let s = ScopeParams::resolve(&u, true);
        assert!(s.owner_id.is_none() && s.jabatan.is_none());
    }

    #[test]
    fn resolve_staff_unit() {
        let id = Uuid::new_v4();
        let u = user(id, Some("Unit A"), false);
        let s = ScopeParams::resolve(&u, true);
        assert!(s.owner_id.is_none());
        assert_eq!(s.jabatan.as_deref(), Some("Unit A"));
    }

    #[test]
    fn resolve_staff_no_unit_own() {
        let id = Uuid::new_v4();
        let u = user(id, None, false);
        let s = ScopeParams::resolve(&u, true);
        assert_eq!(s.owner_id, Some(id));
        assert!(s.jabatan.is_none());
    }
}
