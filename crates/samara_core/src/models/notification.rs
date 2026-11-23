use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NotificationEvent {
    NewExternalUser {
        nama: String,
        emel: String,
        at:   DateTime<Utc>,
    },

    /// Digunakan dalam Fasa 4 (password reset sebenar).
    /// Buat masa ini belum ada endpoint yang trigger event ini.
    #[allow(dead_code)]
    PasswordResetRequest {
        emel: String,
        at:   DateTime<Utc>,
    },

    /// Amaran / makluman domain (cth. pinjaman lewat).
    DomainAlert {
        title: String,
        body:  String,
        at:    DateTime<Utc>,
    },
}