//! Fasa I — label medan, lampiran file, penahanan automatik.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test]
async fn labels_file_and_retention(db: PgPool) {
    let upload_root =
        std::env::temp_dir().join(format!("samara_upload_i_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&upload_root).unwrap();
    std::env::set_var("UPLOAD_DIR", &upload_root);

    let app = TestApp::new(db);
    let mut sa = app.logged_in("fi-sa@ujian.test", "SUPER_ADMIN").await;
    let mut peg = app.logged_in("fi-peg@ujian.test", "PEGAWAI").await;

    let created = sa
        .post(
            "/api/admin/module-wizard/create",
            json!({
                "kod": "x_fail_i",
                "nama": "Fail I",
                "roles": ["PEGAWAI", "SUPER_ADMIN"],
                "fields": [
                    { "name": "tajuk", "label": "Tajuk rekod", "type": "text", "required": true, "searchable": true },
                    { "name": "lampiran", "label": "Lampiran", "type": "file", "required": false }
                ]
            }),
        )
        .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.json);

    let meta = peg.get("/api/registry/x_fail_i/meta").await;
    assert_eq!(meta.status, StatusCode::OK);
    assert_eq!(meta.json["fields"][0]["label"], "Tajuk rekod");
    assert_eq!(meta.json["fields"][1]["type"], "file");

    let stored = samara_core::services::uploads::save_registry_file(
        "x_fail_i",
        "nota.txt",
        b"isi ujian fasa i",
    )
    .await
    .expect("save");

    let row = peg
        .post(
            "/api/registry/x_fail_i",
            json!({ "tajuk": "Dengan lampiran", "lampiran": stored }),
        )
        .await;
    assert_eq!(row.status, StatusCode::OK, "{}", row.json);
    let id = row.json["id"].as_str().unwrap();

    let dl = peg
        .get(&format!("/api/registry/x_fail_i/fail/{stored}"))
        .await;
    assert_eq!(dl.status, StatusCode::OK, "{}", dl.text);
    assert!(dl.text.contains("isi ujian fasa i"));

    let letter = peg.get(&format!("/registry/x_fail_i/surat/{id}")).await;
    assert_eq!(letter.status, StatusCode::OK);

    let bad = peg
        .post(
            "/api/registry/x_fail_i",
            json!({ "tajuk": "Bad", "lampiran": "../etc/passwd" }),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{}", bad.json);

    let get_ret = sa.get("/api/admin/retention").await;
    assert_eq!(get_ret.status, StatusCode::OK, "{}", get_ret.json);
    assert_eq!(get_ret.json["enabled"], false);

    let patch = sa
        .patch(
            "/api/admin/retention",
            json!({ "enabled": true, "audit_days": 90, "mail_days": 120 }),
        )
        .await;
    assert_eq!(patch.status, StatusCode::OK, "{}", patch.json);
    assert_eq!(patch.json["enabled"], true);
    assert_eq!(patch.json["audit_days"], 90);

    let run = sa.post("/api/admin/retention/run", json!({})).await;
    assert_eq!(run.status, StatusCode::OK, "{}", run.json);
    assert_eq!(run.json["status"], "ok");

    let _ = std::fs::remove_dir_all(&upload_root);
}

#[sqlx::test]
async fn registry_upload_over_64kib_uses_global_limit(db: PgPool) {
    // Bukti had auth 64KB tidak ganggu upload registry: fail txt >64KB
    // mesti diterima kerana route registry kekal pada had global 6MiB.
    let upload_root =
        std::env::temp_dir().join(format!("samara_upload_big_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&upload_root).unwrap();
    std::env::set_var("UPLOAD_DIR", &upload_root);

    let app = TestApp::new(db);
    let mut sa = app.logged_in("fi-big-sa@ujian.test", "SUPER_ADMIN").await;
    let mut peg = app.logged_in("fi-big-peg@ujian.test", "PEGAWAI").await;

    let created = sa
        .post(
            "/api/admin/module-wizard/create",
            json!({
                "kod": "x_fail_big",
                "nama": "Fail Big",
                "roles": ["PEGAWAI", "SUPER_ADMIN"],
                "fields": [
                    { "name": "tajuk", "label": "Tajuk rekod", "type": "text", "required": true, "searchable": true },
                    { "name": "lampiran", "label": "Lampiran", "type": "file", "required": false }
                ]
            }),
        )
        .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.json);

    // Fail txt 100KB: lebih besar daripada had auth 64KB, lebih kecil
    // daripada had fail 5MiB dan had body global 6MiB.
    let data = vec![b'x'; 100 * 1024];
    let up = peg
        .post_multipart_file_field(
            "/api/registry/x_fail_big/upload",
            "lampiran",
            "nota_besar.txt",
            &data,
        )
        .await;
    assert_eq!(up.status, StatusCode::OK, "{}", up.json);
    assert_eq!(up.json["field"], "lampiran");
    let stored = up.json["value"].as_str().expect("value").to_string();
    assert!(stored.ends_with(".txt"), "{stored}");

    let dl = peg
        .get(&format!("/api/registry/x_fail_big/fail/{stored}"))
        .await;
    assert_eq!(dl.status, StatusCode::OK, "{}", dl.text);
    assert_eq!(dl.text.len(), data.len());

    let _ = std::fs::remove_dir_all(&upload_root);
}

#[sqlx::test]
async fn presets_include_file_and_labels(db: PgPool) {
    let app = TestApp::new(db);
    let mut sa = app.logged_in("fi-preset@ujian.test", "SUPER_ADMIN").await;
    let list = sa.get("/api/admin/module-wizard/presets").await;
    assert_eq!(list.status, StatusCode::OK);
    let aduan = list.json["presets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "aduan_ringkas")
        .unwrap();
    let fields = aduan["spec"]["fields"].as_array().unwrap();
    assert!(fields.iter().any(|f| f["type"] == "file"));
    assert!(fields.iter().any(|f| f["label"] == "Tajuk"));
}
