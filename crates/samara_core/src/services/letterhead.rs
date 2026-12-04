//! Letterhead organisasi + nombor fail surat.

use chrono::Utc;
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{error::AppError, models::OrgLetterhead};

type HmacSha256 = Hmac<Sha256>;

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

/// Kod sah surat (16 hex): HMAC-SHA256(secret, `{fail_no}|{id}|{kod}`).
pub fn surat_sig(secret: &[u8], fail_no: &str, id: Uuid, kod: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(secret).unwrap_or_else(|_| {
        HmacSha256::new_from_slice(&[0u8; 32]).expect("HMAC key")
    });
    mac.update(fail_no.as_bytes());
    mac.update(b"|");
    mac.update(id.as_bytes());
    mac.update(b"|");
    mac.update(kod.as_bytes());
    let full = hex::encode(mac.finalize().into_bytes());
    full.chars().take(16).collect()
}

/// Semak kod sah (masa malar).
pub fn surat_sig_ok(secret: &[u8], fail_no: &str, id: Uuid, kod: &str, sig: &str) -> bool {
    let expect = surat_sig(secret, fail_no, id, kod);
    let a = expect.as_bytes();
    let b = sig.trim().to_ascii_lowercase();
    let b = b.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    a.iter()
        .zip(b.iter())
        .fold(0u8, |acc, (x, y)| acc | (x ^ y))
        == 0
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surat_sig_stable_and_sensitive() {
        let secret = b"ujian-rahsia-surat-32bytes!!!!!!";
        let id = Uuid::parse_str("11111111-2222-3333-4444-555555555555").unwrap();
        let a = surat_sig(secret, "SAMARA/X/2026/11111111", id, "x_mod");
        let b = surat_sig(secret, "SAMARA/X/2026/11111111", id, "x_mod");
        assert_eq!(a, b);
        assert_eq!(a.len(), 16);
        assert!(surat_sig_ok(secret, "SAMARA/X/2026/11111111", id, "x_mod", &a));
        assert!(!surat_sig_ok(
            secret,
            "SAMARA/X/2026/11111111",
            id,
            "x_mod",
            "0000000000000000"
        ));
        assert_ne!(
            a,
            surat_sig(secret, "SAMARA/X/2026/11111111", id, "other")
        );
    }
}
