//! Dual-control: purge audit perlu Super kedua.
mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;

#[sqlx::test]
async fn audit_purge_requires_second_super(db: sqlx::PgPool) {
    let app = TestApp::with_dual_control(db);
    let mut a = app.logged_in("dual-a@ujian.test", "SUPER_ADMIN").await;
    let mut b = app.logged_in("dual-b@ujian.test", "SUPER_ADMIN").await;

    // Seed satu baris audit lama supaya purge bermakna
    sqlx::query(
        r#"INSERT INTO audit_trails (action, module, detail, created_at)
           VALUES ('TEST', 'TEST', 'lama', NOW() - INTERVAL '60 days')"#,
    )
    .execute(&app.db)
    .await
    .unwrap();

    let req = a
        .post(
            "/api/admin/audit/purge",
            json!({ "days": 30, "target": "audit", "confirm": "PURGE" }),
        )
        .await;
    assert_eq!(req.status, StatusCode::OK, "{}", req.json);
    assert_eq!(req.json["status"], "pending_dual");
    let dual_id = req.json["dual_id"].as_str().expect("dual_id").to_string();

    // Pemohon tidak boleh approve sendiri
    let self_ok = a
        .post(
            &format!("/api/admin/dual-control/{dual_id}/approve"),
            json!({}),
        )
        .await;
    assert_eq!(self_ok.status, StatusCode::BAD_REQUEST, "{}", self_ok.json);

    // Super B lulus
    let ok = b
        .post(
            &format!("/api/admin/dual-control/{dual_id}/approve"),
            json!({}),
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK, "{}", ok.json);
    assert_eq!(ok.json["status"], "executed");
    assert!(ok.json["result"]["audit_deleted"].as_u64().unwrap_or(0) >= 1);
}
