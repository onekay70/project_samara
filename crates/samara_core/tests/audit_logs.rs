//! Ujian audit trail + mail logs (senarai, ringkas, CSV, purge).

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test]
async fn audit_list_ringkas_and_csv(db: PgPool) {
    let app = TestApp::new(db.clone());
    let mut super_a = app.logged_in("audit-super@ujian.test", "SUPER_ADMIN").await;

    // Jana jejak LOGIN melalui login di atas
    let list = super_a.get("/api/admin/audit?per_page=10").await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.json);
    assert!(list.json["total"].as_i64().unwrap_or(0) >= 1);

    let ringkas = super_a.get("/api/admin/audit/ringkas").await;
    assert_eq!(ringkas.status, StatusCode::OK, "{}", ringkas.json);
    assert!(ringkas.json["audit_24h"].as_i64().unwrap_or(0) >= 1);

    let csv = super_a.get("/api/admin/audit/export.csv?module=AUTH").await;
    assert_eq!(csv.status, StatusCode::OK, "{}", csv.text);
    assert!(csv.text.contains("id,created_at,module,action"));
    assert!(csv
        .headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .contains("text/csv"));

    // PEGAWAI tidak lagi mempunyai admin.akses selepas pemisahan peranan.
    let mut pegawai = app.logged_in("audit-peg@ujian.test", "PEGAWAI").await;
    assert_eq!(
        pegawai.get("/api/admin/audit").await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        pegawai.get("/api/admin/mail-logs").await.status,
        StatusCode::FORBIDDEN
    );

    // Luaran tidak boleh
    let mut luar = app
        .logged_in("audit-luar@ujian.test", "PENGGUNA_LUARAN")
        .await;
    assert_eq!(
        luar.get("/api/admin/audit").await.status,
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test]
async fn mail_logs_csv_and_purge_super_only(db: PgPool) {
    let app = TestApp::new(db.clone());

    sqlx::query(
        r#"INSERT INTO mail_logs (recipient, subject, body, status, error, created_at)
           VALUES
             ('a@ujian.test', 'Ok', NULL, 'SUCCESS', NULL, NOW()),
             ('b@ujian.test', 'Gagal', NULL, 'FAILED', 'smtp timeout', NOW() - INTERVAL '40 days'),
             ('c@ujian.test', 'Lama', NULL, 'SUCCESS', NULL, NOW() - INTERVAL '40 days')"#,
    )
    .execute(&db)
    .await
    .unwrap();

    let mut super_a = app.logged_in("mail-super@ujian.test", "SUPER_ADMIN").await;

    let list = super_a.get("/api/admin/mail-logs?status=FAILED").await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.json);
    assert!(list.json["total"].as_i64().unwrap_or(0) >= 1);

    let csv = super_a
        .get("/api/admin/mail-logs/export.csv?status=FAILED")
        .await;
    assert_eq!(csv.status, StatusCode::OK);
    assert!(csv.text.contains("recipient,subject,status"));
    assert!(csv.text.contains("smtp timeout") || csv.text.contains("FAILED"));

    let mut pegawai = app.logged_in("mail-peg@ujian.test", "PEGAWAI").await;
    assert_eq!(
        pegawai
            .post(
                "/api/admin/audit/purge",
                json!({ "days": 30, "target": "mail" })
            )
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    let no_confirm = super_a
        .post(
            "/api/admin/audit/purge",
            json!({ "days": 30, "target": "mail" }),
        )
        .await;
    assert_eq!(
        no_confirm.status,
        StatusCode::BAD_REQUEST,
        "{}",
        no_confirm.json
    );

    let purge = super_a
        .post(
            "/api/admin/audit/purge",
            json!({ "days": 30, "target": "mail", "confirm": "PURGE" }),
        )
        .await;
    assert_eq!(purge.status, StatusCode::OK, "{}", purge.json);
    assert!(purge.json["mail_deleted"].as_u64().unwrap_or(0) >= 1);

    let (n_old,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM mail_logs WHERE created_at < NOW() - INTERVAL '30 days'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(n_old, 0);
}
