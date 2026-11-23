use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct AuditTrailView {
    pub id:         Uuid,
    pub user_id:    Option<Uuid>,
    pub user_emel:  Option<String>,
    pub action:     String,
    pub module:     String,
    pub entity:     Option<String>,
    pub detail:     Option<String>,
    pub ip_address: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct PagedAudit {
    pub data:        Vec<AuditTrailView>,
    pub total:       i64,
    pub page:        i64,
    pub per_page:    i64,
    pub total_pages: i64,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct MailLogView {
    pub id:         Uuid,
    pub recipient:  String,
    pub subject:    String,
    pub status:     String,
    pub error:      Option<String>,
    pub created_at: DateTime<Utc>,
    pub sent_at:    Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
pub struct PagedMail {
    pub data:        Vec<MailLogView>,
    pub total:       i64,
    pub page:        i64,
    pub per_page:    i64,
    pub total_pages: i64,
}