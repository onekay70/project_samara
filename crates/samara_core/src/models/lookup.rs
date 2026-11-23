use serde::{Deserialize, Serialize};
use sqlx::FromRow;

// ---------- Row types ----------
#[derive(Debug, Clone, FromRow, Serialize)]
pub struct LookupItem {
    pub kod:       String,
    pub nama:      String,
    pub is_active: bool,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct BandarItem {
    pub kod:        String,
    pub negeri_kod: String,
    pub nama:       String,
    pub is_active:  bool,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct DaerahItem {
    pub kod:        String,
    pub bandar_kod: String,
    pub nama:       String,
    pub is_active:  bool,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct MukimItem {
    pub kod:        String,
    pub daerah_kod: String,
    pub nama:       String,
    pub is_active:  bool,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct PoskodItem {
    pub kod:        String,
    pub bandar_kod: String,
    pub poskod:     String,
    pub is_active:  bool,
}

// ---------- Generic paginated wrapper ----------
#[derive(Debug, Serialize)]
pub struct Paged<T> {
    pub data:        Vec<T>,
    pub total:       i64,
    pub page:        i64,
    pub per_page:    i64,
    pub total_pages: i64,
}

// ---------- Payload ----------
#[derive(Debug, Deserialize)]
pub struct LookupPayload {
    pub kod:       Option<String>,
    pub nama:      Option<String>,
    pub poskod:    Option<String>,
    pub parent:    Option<String>,   // negeri_kod / bandar_kod / daerah_kod / mukim_kod
    pub is_active: Option<bool>,
}