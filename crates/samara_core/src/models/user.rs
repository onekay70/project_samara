use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

// =====================================================================
//  Peranan & kebenaran — DATA dalam jadual `roles` (bukan enum).
//  Aplikasi yang menggunakan enjin menambah peranan sendiri melalui
//  migrasi (`INSERT INTO roles ...`). Pemalar di bawah hanyalah nama
//  peranan TERAS yang dibekalkan enjin.
// =====================================================================
pub mod roles {
    pub const SUPER_ADMIN:     &str = "SUPER_ADMIN";
    pub const PEGAWAI:         &str = "PEGAWAI";
    pub const PENGGUNA_LUARAN: &str = "PENGGUNA_LUARAN";
}

/// Nama kebenaran yang digunakan oleh enjin. Modul aplikasi boleh mentakrif sendiri
/// (cth. `"inventori.lulus"`) dan memberikannya kepada peranan melalui `roles.kebenaran`.
pub mod perms {
    /// Kebenaran khas: lulus semua semakan.
    pub const SEMUA: &str = "*";
    /// Akses ke kawasan pentadbiran (`/admin/*`).
    pub const ADMIN_AKSES: &str = "admin.akses";
    /// Lihat jejak audit & log mel.
    pub const AUDIT_LIHAT: &str = "audit.lihat";
    /// Urus pengguna (CRUD admin).
    pub const PENGGUNA_URUS: &str = "pengguna.urus";
    /// Urus enable/disable modul aplikasi.
    pub const MODUL_URUS: &str = "modul.urus";
}

/// Lajur + subquery peranan untuk `UserView` — gunakan dengan
/// `format!("SELECT {USER_VIEW_COLUMNS} FROM users u WHERE ...")`.
/// Alias jadual MESTI `u`. `role` = peranan bertahap tertinggi.
pub const USER_VIEW_COLUMNS: &str = r#"
    u.id, u.nama_penuh, u.emel, u.no_telefon, u.no_kp, u.jabatan,
    COALESCE((SELECT ur.role_kod FROM user_roles ur JOIN roles r ON r.kod = ur.role_kod
               WHERE ur.user_id = u.id
               ORDER BY r.tahap DESC, ur.role_kod LIMIT 1), '')::text AS role,
    u.status, u.require_password_change, u.created_at,
    COALESCE((SELECT array_agg(ur.role_kod::text ORDER BY r.tahap DESC, ur.role_kod)
                FROM user_roles ur JOIN roles r ON r.kod = ur.role_kod
               WHERE ur.user_id = u.id),
             ARRAY[]::text[]) AS roles
"#;

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct UserView {
    pub id:                       Uuid,
    pub nama_penuh:               String,
    pub emel:                     String,
    pub no_telefon:               Option<String>,
    pub no_kp:                    Option<String>,
    pub jabatan:                  Option<String>,
    pub role:                     String,            // peranan utama (tahap tertinggi)
    pub roles:                    Vec<String>,
    pub status:                   String,
    pub require_password_change:  bool,
    pub created_at:               DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct UserAuthRow {
    pub id:                       Uuid,
    pub nama_penuh:               String,
    pub kata_laluan_hash:         String,
    pub status:                   String,
    pub require_password_change:  bool,
    pub failed_attempts:          i32,
    pub locked_until:             Option<DateTime<Utc>>,
    pub session_version:          i32,
}

// Snapshot untuk reset/forgot (No KP + Emel)
#[derive(Debug, Clone, FromRow)]
pub struct UserLookupRow {
    pub id:         Uuid,
    pub nama_penuh: String,
    pub emel:       String,
    pub no_kp:      Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PagedUsers {
    pub data:        Vec<UserView>,
    pub total:       i64,
    pub page:        i64,
    pub per_page:    i64,
    pub total_pages: i64,
}
