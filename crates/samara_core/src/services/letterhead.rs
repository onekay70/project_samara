//! Letterhead organisasi + nombor fail surat.

use chrono::Utc;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{error::AppError, models::OrgLetterhead};

const SELECT: &str = r#"
    SELECT id, org_name, jabatan, alamat, rujukan_prefix, sign_label, updated_at
    FROM org_letterhead WHERE id = 1
"#;

pub async fn load(db: &PgPool) -> Result<OrgLetterhead, AppError> {
    let row: OrgLetterhead = sqlx::query_as(SELECT).fetch_one(db).await?;
    Ok(row)
}

/// Nombor fail: `{PREFIX}/{MODUL}/{YYYY}/{8-uuid}`.
pub fn fail_number(prefix: &str, modul_kod: &str, id: Uuid) -> String {
    let pre = prefix.trim();
    let pre = if pre.is_empty() { "SAMARA" } else { pre };
    let short = id
        .as_simple()
        .to_string()
        .chars()
        .take(8)
        .collect::<String>()
        .to_ascii_uppercase();
    format!(
        "{}/{}/{}/{}",
        pre.to_ascii_uppercase(),
        modul_kod.to_ascii_uppercase(),
        Utc::now().format("%Y"),
        short
    )
}

/// JSON untuk meta surat / API.
pub fn to_public_json(lh: &OrgLetterhead, app_name: &str) -> Value {
    let org = if lh.org_name.trim().is_empty() {
        app_name
    } else {
        lh.org_name.trim()
    };
    json!({
        "org_name": org,
        "jabatan": lh.jabatan.trim(),
        "alamat": lh.alamat.trim(),
        "rujukan_prefix": if lh.rujukan_prefix.trim().is_empty() {
            "SAMARA"
        } else {
            lh.rujukan_prefix.trim()
        },
        "sign_label": if lh.sign_label.trim().is_empty() {
            "Disahkan oleh"
        } else {
            lh.sign_label.trim()
        },
    })
}
