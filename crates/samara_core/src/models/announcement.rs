use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "announcement_type", rename_all = "UPPERCASE")]
#[serde(rename_all = "UPPERCASE")]
pub enum AnnouncementType {
    Info,
    Warning,
    Promo,
}

impl AnnouncementType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Info    => "INFO",
            Self::Warning => "WARNING",
            Self::Promo   => "PROMO",
        }
    }
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct AnnouncementView {
    pub id:         Uuid,
    pub title:      String,
    pub content:    String,
    #[sqlx(rename = "type")]
    pub kind:       AnnouncementType,
    pub is_active:  bool,
    pub starts_at:  DateTime<Utc>,
    pub ends_at:    Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct PagedAnnouncements {
    pub data:        Vec<AnnouncementView>,
    pub total:       i64,
    pub page:        i64,
    pub per_page:    i64,
    pub total_pages: i64,
}

#[derive(Debug, Deserialize)]
pub struct CreateAnnouncement {
    pub title:    String,
    pub content:  String,
    pub kind:     String,          // "INFO" | "WARNING" | "PROMO"
    pub ends_at:  Option<String>,  // ISO8601, opsional
}

#[derive(Debug, Deserialize)]
pub struct UpdateAnnouncement {
    pub title:     Option<String>,
    pub content:   Option<String>,
    pub kind:      Option<String>,
    pub is_active: Option<bool>,
    pub ends_at:   Option<String>,
}