use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

/// Event SSE (isyarat / wakeup). Payload penuh inbox datang dari API.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NotificationEvent {
    NewExternalUser {
        nama: String,
        emel: String,
        at: DateTime<Utc>,
    },

    #[allow(dead_code)]
    PasswordResetRequest { emel: String, at: DateTime<Utc> },

    /// Amaran / makluman domain (cth. pinjaman lewat).
    DomainAlert {
        title: String,
        body: String,
        at: DateTime<Utc>,
    },

    /// Isyarat ringkas: klien patut muat semula inbox dari API.
    InboxChanged { at: DateTime<Utc> },
}

pub mod notif_kinds {
    pub const NEW_EXTERNAL_USER: &str = "new_external_user";
    pub const DOMAIN_ALERT: &str = "domain_alert";
    pub const PASSWORD_RESET: &str = "password_reset_request";
    pub const DUAL_CONTROL: &str = "dual_control";
    pub const INCIDENT: &str = "security_incident";
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct UserNotification {
    pub id: Uuid,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub created_at: DateTime<Utc>,
    pub read_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
pub struct NotificationListQuery {
    #[serde(default = "d_page")]
    pub page: i64,
    #[serde(default = "d_pp")]
    pub per_page: i64,
    #[serde(default)]
    pub unread_only: bool,
}

fn d_page() -> i64 {
    1
}
fn d_pp() -> i64 {
    20
}
