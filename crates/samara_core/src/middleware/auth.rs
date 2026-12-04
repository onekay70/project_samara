use async_trait::async_trait;
use axum::{extract::FromRequestParts, http::request::Parts};
use sqlx::PgPool;
use tower_sessions::Session;
use uuid::Uuid;

use crate::{error::AppError, models::perms};

// ---------------------------------------------------------------------
//  Sesi "hidup" — status, peranan, kebenaran & versi sesi disemak terhadap DB
//  pada SETIAP permintaan (oleh middleware `enforce_pw_change`), supaya
//  pengguna yang dinyahaktif / dipadam / ditukar peranan / direset kata
//  laluannya tidak mengekalkan akses melalui sesi lama.
// ---------------------------------------------------------------------
pub const SESSION_USER_ID: &str = "user_id";
pub const SESSION_VERSION: &str = "sv";

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct LiveUser {
    pub id: Uuid,
    pub nama_penuh: String,
    pub status: String,
    pub require_password_change: bool,
    pub totp_enabled: bool,
    pub session_version: i32,
    /// Unit/bahagian (skop rekod registry).
    pub jabatan: Option<String>,
    /// Kod peranan, tahap tertinggi dahulu.
    pub roles: Vec<String>,
    /// Gabungan `kebenaran` semua peranan.
    pub permissions: Vec<String>,
}

/// Muat pengguna daripada DB berdasarkan sesi. `Ok(None)` = tiada sesi sah
/// (tiada login, pengguna dipadam, tidak aktif, atau versi sesi tidak sepadan).
pub async fn load_live_user(db: &PgPool, session: &Session) -> Result<Option<LiveUser>, AppError> {
    let Some(uid) = session.get::<Uuid>(SESSION_USER_ID).await.ok().flatten() else {
        return Ok(None);
    };
    let sv: Option<i32> = session.get(SESSION_VERSION).await.ok().flatten();

    let row: Option<LiveUser> = sqlx::query_as(
        r#"SELECT u.id, u.nama_penuh, u.status, u.require_password_change,
                  COALESCE(u.totp_enabled, FALSE) AS totp_enabled,
                  u.session_version, u.jabatan,
                  COALESCE((SELECT array_agg(ur.role_kod::text ORDER BY r.tahap DESC, ur.role_kod)
                              FROM user_roles ur JOIN roles r ON r.kod = ur.role_kod
                             WHERE ur.user_id = u.id), ARRAY[]::text[]) AS roles,
                  COALESCE((SELECT array_agg(DISTINCT p)
                              FROM user_roles ur JOIN roles r ON r.kod = ur.role_kod,
                                   unnest(r.kebenaran) AS p
                             WHERE ur.user_id = u.id), ARRAY[]::text[]) AS permissions
           FROM users u WHERE u.id = $1"#,
    )
    .bind(uid)
    .fetch_optional(db)
    .await?;

    Ok(row.filter(|u| u.status == "AKTIF" && sv == Some(u.session_version)))
}

// ---------------------------------------------------------------------
//  AuthUser
// ---------------------------------------------------------------------
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: Uuid,
    pub nama_penuh: String,
    pub role: String, // peranan utama (tahap tertinggi)
    pub roles: Vec<String>,
    pub permissions: Vec<String>,
    /// Unit/bahagian untuk skop rekod (Fasa N).
    pub jabatan: Option<String>,
}

impl AuthUser {
    /// Pengguna ada peranan ini?
    pub fn has_role(&self, kod: &str) -> bool {
        self.roles.iter().any(|r| r == kod)
    }

    /// Super: ada kebenaran `*`.
    pub fn is_super(&self) -> bool {
        self.permissions.iter().any(|p| p == perms::SEMUA)
    }

    /// Pengguna ada kebenaran `perm`? (`*` melepasi semua.)
    pub fn can(&self, perm: &str) -> bool {
        self.is_super() || self.permissions.iter().any(|p| p == perm)
    }

    /// Kegunaan dalam handler modul: `user.require("inventori.lulus")?;`
    pub fn require(&self, perm: &str) -> Result<(), AppError> {
        if self.can(perm) {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    }

    /// Boleh masuk kawasan pentadbiran?
    pub fn is_admin(&self) -> bool {
        self.can(perms::ADMIN_AKSES)
    }
}

#[async_trait]
impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
{
    type Rejection = AppError;

    /// `LiveUser` diletakkan dalam request extensions oleh middleware
    /// `enforce_pw_change` (yang menyemak DB). Tiada ia = tiada sesi sah.
    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let u = parts
            .extensions
            .get::<LiveUser>()
            .ok_or(AppError::Unauthorized)?;

        Ok(AuthUser {
            id: u.id,
            nama_penuh: u.nama_penuh.clone(),
            role: u.roles.first().cloned().unwrap_or_default(),
            roles: u.roles.clone(),
            permissions: u.permissions.clone(),
            jabatan: u.jabatan.clone(),
        })
    }
}

// ---------------------------------------------------------------------
//  AdminUser — ada kebenaran `admin.akses` (atau `*`)
// ---------------------------------------------------------------------
#[derive(Debug, Clone)]
pub struct AdminUser(pub AuthUser);

#[async_trait]
impl<S> FromRequestParts<S> for AdminUser
where
    S: Send + Sync,
{
    type Rejection = AppError;
    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let u = AuthUser::from_request_parts(parts, state).await?;
        if !u.is_admin() {
            return Err(AppError::Forbidden);
        }
        Ok(AdminUser(u))
    }
}

// ---------------------------------------------------------------------
//  SuperAdmin — kebenaran `*` sahaja
// ---------------------------------------------------------------------
#[derive(Debug, Clone)]
pub struct SuperAdmin(pub AuthUser);

#[async_trait]
impl FromRequestParts<crate::state::AppState> for SuperAdmin {
    type Rejection = AppError;
    async fn from_request_parts(
        parts: &mut Parts,
        state: &crate::state::AppState,
    ) -> Result<Self, Self::Rejection> {
        let u = AuthUser::from_request_parts(parts, state).await?;
        if !u.is_super() {
            crate::services::log_audit(
                &state.db,
                Some(u.id),
                Some(&u.nama_penuh),
                "FORBIDDEN",
                "AUTH",
                Some(parts.uri.path()),
                Some("Akses Super Admin ditolak"),
                None,
                None,
            )
            .await;
            return Err(AppError::Forbidden);
        }
        Ok(SuperAdmin(u))
    }
}

// ---------------------------------------------------------------------
//  PageUser — untuk halaman HTML (redirect ke /login jika tiada sesi)
// ---------------------------------------------------------------------
#[derive(Debug, Clone)]
pub struct PageUser(#[allow(dead_code)] pub AuthUser);

#[async_trait]
impl<S> FromRequestParts<S> for PageUser
where
    S: Send + Sync,
{
    type Rejection = AppError;
    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match AuthUser::from_request_parts(parts, state).await {
            Ok(u) => Ok(PageUser(u)),
            Err(_) => Err(AppError::Redirect("/login".into())),
        }
    }
}

// =====================================================================
//  AdminPage — untuk halaman HTML admin
//  - Tiada sesi      → redirect /login
//  - Bukan admin     → redirect /portal/dashboard (atau /)
//  - Admin           → teruskan
// =====================================================================
#[derive(Debug, Clone)]
pub struct AdminPage(pub AuthUser);

#[async_trait]
impl<S> FromRequestParts<S> for AdminPage
where
    S: Send + Sync,
{
    type Rejection = AppError;
    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match AuthUser::from_request_parts(parts, state).await {
            Ok(u) => {
                if u.is_admin() {
                    Ok(AdminPage(u))
                } else if u.has_role(crate::models::roles::PEGAWAI) {
                    // Pegawai dalaman — dashboard domain, bukan portal awam
                    Err(AppError::Redirect("/dashboard".into()))
                } else {
                    Err(AppError::Redirect("/portal/dashboard".into()))
                }
            }
            Err(_) => Err(AppError::Redirect("/login".into())),
        }
    }
}

// =====================================================================
//  SuperAdminPage — halaman HTML khusus Super Admin
// =====================================================================
#[derive(Debug, Clone)]
pub struct SuperAdminPage(#[allow(dead_code)] pub AuthUser);

#[async_trait]
impl<S> FromRequestParts<S> for SuperAdminPage
where
    S: Send + Sync,
{
    type Rejection = AppError;
    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match AuthUser::from_request_parts(parts, state).await {
            Ok(u) => {
                if u.is_super() {
                    Ok(SuperAdminPage(u))
                } else if u.has_role(crate::models::roles::PEGAWAI) {
                    Err(AppError::Redirect("/dashboard".into()))
                } else {
                    Err(AppError::Redirect("/portal/dashboard".into()))
                }
            }
            Err(_) => Err(AppError::Redirect("/login".into())),
        }
    }
}
