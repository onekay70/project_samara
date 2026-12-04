//! Fasa M — bilingual lite / e-surat hash / a11y skip.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test]
async fn surat_sig_verify_roundtrip(db: PgPool) {
    let app = TestApp::new(db);
    let mut sa = app.logged_in("fm-sa@ujian.test", "SUPER_ADMIN").await;
    let mut peg = app.logged_in("fm-peg@ujian.test", "PEGAWAI").await;

    let created = sa
        .post(
            "/api/admin/module-wizard/create",
            json!({
                "kod": "x_surat_m",
                "nama": "Surat M",
                "roles": ["PEGAWAI", "SUPER_ADMIN"],
                "fields": [
                    { "name": "tajuk", "label": "Tajuk", "type": "text", "required": true, "searchable": true }
                ]
            }),
        )
        .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.json);

    let row = peg
        .post(
            "/api/registry/x_surat_m",
            json!({ "tajuk": "Surat ujian" }),
        )
        .await;
    assert_eq!(row.status, StatusCode::OK, "{}", row.json);
    let id = row.json["id"].as_str().unwrap();

    let letter = peg.get(&format!("/registry/x_surat_m/surat/{id}")).await;
    assert_eq!(letter.status, StatusCode::OK);
    assert!(letter.text.contains("Kod sah:"));
    let sig = letter
        .text
        .split("id=\"surat-sig\">")
        .nth(1)
        .and_then(|s| s.split('<').next())
        .unwrap_or("")
        .trim()
        .to_string();
    assert_eq!(sig.len(), 16, "sig={sig}");

    let ok = peg
        .get(&format!(
            "/api/registry/x_surat_m/surat/{id}/verify?sig={sig}"
        ))
        .await;
    assert_eq!(ok.status, StatusCode::OK, "{}", ok.json);
    assert_eq!(ok.json["valid"], true);

    let bad = peg
        .get(&format!(
            "/api/registry/x_surat_m/surat/{id}/verify?sig=0000000000000000"
        ))
        .await;
    assert_eq!(bad.status, StatusCode::OK, "{}", bad.json);
    assert_eq!(bad.json["valid"], false);
}
