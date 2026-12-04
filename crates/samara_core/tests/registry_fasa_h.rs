//! Fasa H — letterhead rasmi, preset wizard, surat + mode PDF.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test]
async fn letterhead_and_official_letter(db: PgPool) {
    let app = TestApp::new(db.clone());
    let mut sa = app.logged_in("fh-sa@ujian.test", "SUPER_ADMIN").await;
    let mut peg = app.logged_in("fh-peg@ujian.test", "PEGAWAI").await;

    let upd = sa
        .patch(
            "/api/admin/letterhead",
            json!({
                "org_name": "Jabatan Ujian SAMARA",
                "jabatan": "Bahagian ICT",
                "alamat": "Aras 1, Bangunan Ujian\nPutrajaya",
                "rujukan_prefix": "JUS",
                "sign_label": "Disahkan oleh"
            }),
        )
        .await;
    assert_eq!(upd.status, StatusCode::OK, "{}", upd.json);
    assert_eq!(upd.json["default"]["org_name"], "Jabatan Ujian SAMARA");
    assert_eq!(upd.json["default"]["rujukan_prefix"], "JUS");

    let get = sa.get("/api/admin/letterhead").await;
    assert_eq!(get.status, StatusCode::OK);
    assert_eq!(get.json["default"]["jabatan"], "Bahagian ICT");
    assert!(get.json["units"].as_array().is_some());

    let pub_lh = peg.get("/api/letterhead").await;
    assert_eq!(pub_lh.status, StatusCode::OK, "{}", pub_lh.json);
    assert_eq!(pub_lh.json["org_name"], "Jabatan Ujian SAMARA");

    let created = sa
        .post(
            "/api/admin/module-wizard/create",
            json!({
                "kod": "x_surat_h",
                "nama": "Surat H",
                "roles": ["PEGAWAI", "SUPER_ADMIN"],
                "fields": [
                    { "name": "tajuk", "type": "text", "required": true, "searchable": true }
                ]
            }),
        )
        .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.json);

    let row = peg
        .post(
            "/api/registry/x_surat_h",
            json!({ "tajuk": "Memo rasmi" }),
        )
        .await;
    assert_eq!(row.status, StatusCode::OK, "{}", row.json);
    let id = row.json["id"].as_str().unwrap();

    let letter = peg
        .get(&format!("/registry/x_surat_h/surat/{id}"))
        .await;
    assert_eq!(letter.status, StatusCode::OK);
    assert!(
        letter.text.contains("Jabatan Ujian SAMARA"),
        "letterhead org missing: {}",
        &letter.text[..letter.text.len().min(400)]
    );
    assert!(letter.text.contains("No. Fail:") || letter.text.contains("JUS/"));
    assert!(letter.text.contains("Bahagian ICT"));

    let pdf_mode = peg
        .get(&format!("/registry/x_surat_h/surat/{id}?print=1"))
        .await;
    assert_eq!(pdf_mode.status, StatusCode::OK);
    assert!(pdf_mode.text.contains("data-autoprint=\"1\""));
}

#[sqlx::test]
async fn presets_list_and_create(db: PgPool) {
    let app = TestApp::new(db);
    let mut sa = app.logged_in("fh-preset@ujian.test", "SUPER_ADMIN").await;

    let list = sa.get("/api/admin/module-wizard/presets").await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.json);
    let presets = list.json["presets"].as_array().unwrap();
    assert!(presets.len() >= 3);
    let ids: Vec<&str> = presets
        .iter()
        .filter_map(|p| p["id"].as_str())
        .collect();
    assert!(ids.contains(&"aduan_ringkas"));
    assert!(ids.contains(&"permohonan"));
    assert!(ids.contains(&"inventori_ringan"));

    let created = sa
        .post(
            "/api/admin/module-wizard/create-from-preset",
            json!({
                "preset_id": "permohonan",
                "kod": "x_mohon_h",
                "nama": "Permohonan Ujian H"
            }),
        )
        .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.json);
    assert_eq!(created.json["kod"], "x_mohon_h");
    assert!(created.json["ui_url"].as_str().unwrap().contains("x_mohon_h"));

    let bad = sa
        .post(
            "/api/admin/module-wizard/create-from-preset",
            json!({ "preset_id": "tiada_langsung" }),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{}", bad.json);
}
