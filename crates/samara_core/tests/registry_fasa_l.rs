//! Fasa L — Gov Readiness: allow_delete + audit tarikh.

mod common;

use axum::http::StatusCode;
use chrono::Utc;
use common::*;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test]
async fn allow_delete_false_blocks_soft_delete(db: PgPool) {
    let app = TestApp::new(db);
    let mut sa = app.logged_in("fl-sa@ujian.test", "SUPER_ADMIN").await;
    let mut peg = app.logged_in("fl-peg@ujian.test", "PEGAWAI").await;

    let created = sa
        .post(
            "/api/admin/module-wizard/create",
            json!({
                "kod": "x_nodelete",
                "nama": "No Delete",
                "roles": ["PEGAWAI", "SUPER_ADMIN"],
                "fields": [
                    { "name": "tajuk", "label": "Tajuk", "type": "text", "required": true, "searchable": true }
                ],
                "governance": {
                    "allow_delete": false,
                    "classification": "TERHAD"
                }
            }),
        )
        .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.json);

    let meta = peg.get("/api/registry/x_nodelete/meta").await;
    assert_eq!(meta.status, StatusCode::OK);
    assert_eq!(meta.json["governance"]["allow_delete"], false);

    let row = peg
        .post(
            "/api/registry/x_nodelete",
            json!({ "tajuk": "Kekal" }),
        )
        .await;
    assert_eq!(row.status, StatusCode::OK, "{}", row.json);
    let id = row.json["id"].as_str().unwrap();

    let del = peg
        .send(
            axum::http::Method::DELETE,
            &format!("/api/registry/x_nodelete/{id}"),
            None,
        )
        .await;
    assert_eq!(del.status, StatusCode::FORBIDDEN, "{}", del.json);
}

#[sqlx::test]
async fn preset_permohonan_disallows_delete(db: PgPool) {
    let app = TestApp::new(db);
    let mut sa = app.logged_in("fl-preset@ujian.test", "SUPER_ADMIN").await;
    let list = sa.get("/api/admin/module-wizard/presets").await;
    assert_eq!(list.status, StatusCode::OK);
    let p = list.json["presets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "permohonan")
        .unwrap();
    assert_eq!(p["spec"]["governance"]["allow_delete"], false);
}

#[sqlx::test]
async fn audit_csv_date_filter_and_id(db: PgPool) {
    let app = TestApp::new(db);
    let mut sa = app.logged_in("fl-audit@ujian.test", "SUPER_ADMIN").await;
    let today = Utc::now().date_naive().format("%Y-%m-%d").to_string();

    let bad = sa
        .get("/api/admin/audit/export.csv?from=2026-12-10&to=2026-12-01")
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{}", bad.text);

    let csv = sa
        .get(&format!(
            "/api/admin/audit/export.csv?module=AUTH&from={today}&to={today}"
        ))
        .await;
    assert_eq!(csv.status, StatusCode::OK, "{}", csv.text);
    assert!(csv.text.starts_with("id,created_at,module,action,"));
    assert!(csv.text.contains("AUTH"));
}
