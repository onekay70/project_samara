//! Fasa D — Wizard Module Registry (preview + create + RBAC lihat/urus).

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;

fn sample_spec(kod: &str) -> serde_json::Value {
    json!({
        "kod": kod,
        "nama": "Ujian Wizard",
        "keterangan": "Modul dari wizard Fasa D",
        "roles": ["PEGAWAI", "SUPER_ADMIN"],
        "sort_order": 920,
        "menu_icon": "🧪",
        "fields": [
            { "name": "tajuk", "type": "text", "required": true, "searchable": true },
            { "name": "status", "type": "select", "required": true, "options": ["BARU", "OK"] }
        ]
    })
}

#[sqlx::test]
async fn wizard_preview_and_create_then_crud(db: PgPool) {
    let app = TestApp::new(db.clone());
    let mut sa = app.logged_in("wiz-sa@ujian.test", "SUPER_ADMIN").await;
    let mut peg = app.logged_in("wiz-peg@ujian.test", "PEGAWAI").await;
    let mut luar = app
        .logged_in("wiz-luar@ujian.test", "PENGGUNA_LUARAN")
        .await;

    let bad = peg
        .post("/api/admin/module-wizard/preview", sample_spec("x_wizard"))
        .await;
    assert_eq!(bad.status, StatusCode::FORBIDDEN, "{}", bad.json);

    let prev = sa
        .post("/api/admin/module-wizard/preview", sample_spec("x_wizard"))
        .await;
    assert_eq!(prev.status, StatusCode::OK, "{}", prev.json);
    assert!(prev.json["sql"]
        .as_str()
        .unwrap_or("")
        .contains("CREATE TABLE"));
    assert_eq!(prev.json["perm_lihat"], "x_wizard.lihat");
    assert_eq!(prev.json["perm_urus"], "x_wizard.urus");

    let created = sa
        .post("/api/admin/module-wizard/create", sample_spec("x_wizard"))
        .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.json);
    assert_eq!(created.json["ui_url"], "/registry/x_wizard");

    let dup = sa
        .post("/api/admin/module-wizard/create", sample_spec("x_wizard"))
        .await;
    assert_eq!(dup.status, StatusCode::BAD_REQUEST, "{}", dup.json);

    // Pegawai dapat kebenaran selepas wizard — perlu sesi baharu (permissions dibaca setiap request)
    let meta = peg.get("/api/registry/x_wizard/meta").await;
    assert_eq!(meta.status, StatusCode::OK, "{}", meta.json);

    let row = peg
        .post(
            "/api/registry/x_wizard",
            json!({ "tajuk": "Alpha", "status": "BARU" }),
        )
        .await;
    assert_eq!(row.status, StatusCode::OK, "{}", row.json);

    let forbid = luar.get("/api/registry/x_wizard/meta").await;
    assert_eq!(forbid.status, StatusCode::FORBIDDEN);

    // Lihat sahaja: buang urus dari PEGAWAI
    sqlx::query(
        "UPDATE roles SET kebenaran = array_remove(kebenaran, 'x_wizard.urus') WHERE kod = 'PEGAWAI'",
    )
    .execute(&db)
    .await
    .unwrap();

    let read_ok = peg.get("/api/registry/x_wizard").await;
    assert_eq!(read_ok.status, StatusCode::OK, "{}", read_ok.json);

    let write_deny = peg
        .post(
            "/api/registry/x_wizard",
            json!({ "tajuk": "Beta", "status": "OK" }),
        )
        .await;
    assert_eq!(
        write_deny.status,
        StatusCode::FORBIDDEN,
        "{}",
        write_deny.json
    );
}

#[sqlx::test]
async fn wizard_rejects_reserved_kod(db: PgPool) {
    let app = TestApp::new(db);
    let mut sa = app.logged_in("wiz-res@ujian.test", "SUPER_ADMIN").await;
    let r = sa
        .post("/api/admin/module-wizard/preview", sample_spec("admin"))
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.json);
}
