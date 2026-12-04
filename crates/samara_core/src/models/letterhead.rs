use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Letterhead rasmi (satu baris lalai, atau override unit tanpa `id`).
#[derive(Debug, Clone, FromRow, Serialize)]
pub struct OrgLetterhead {
    pub id: i16,
    pub org_name: String,
    pub jabatan: String,
    pub alamat: String,
    pub rujukan_prefix: String,
    pub sign_label: String,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateOrgLetterhead {
    pub org_name: Option<String>,
    pub jabatan: Option<String>,
    pub alamat: Option<String>,
    pub rujukan_prefix: Option<String>,
    pub sign_label: Option<String>,
    /// Jika ditetapkan → simpan/kemaskini override untuk unit ini (nama master jabatan).
    #[serde(default)]
    pub untuk_jabatan: Option<String>,
}
