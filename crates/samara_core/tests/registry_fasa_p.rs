//! Fasa P — retensi layak-lupus + penapis jabatan UI/API.
mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test]
async fn list_includes_jabatan_and_filter(db: PgPool) {
    let app = TestApp::new(db.clone());
    let mut sa = app.logged_in("fp-sa@ujian.test", "SUPER_ADMIN").await;
    let mut a = app.logged_in("fp-a@ujian.test", "PEGAWAI").await;
    let mut b = app.logged_in("fp-b@ujian.test", "PEGAWAI").await;
    app.set_jabatan("fp-a@ujian.test", Some("Unit P")).await;
    app.set_jabatan("fp-b@ujian.test", Some("Unit Q")).await;

    assert_eq!(
        sa.post(
            "/api/admin/module-wizard/create",
            json!({
                "kod": "x_fasa_p",
                "nama": "Fasa P",
                "roles": ["PEGAWAI", "SUPER_ADMIN"],
                "fields": [
                    { "name": "tajuk", "type": "text", "required": true, "searchable": true }
                ],
                "governance": { "retention_years": 7, "allow_delete": true }
            }),
        )
        .await
        .status,
        StatusCode::OK
    );

    assert_eq!(
        a.post("/api/registry/x_fasa_p", json!({ "tajuk": "Dari P" }))
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        b.post("/api/registry/x_fasa_p", json!({ "tajuk": "Dari Q" }))
            .await
            .status,
        StatusCode::OK
    );

    let all = sa.get("/api/registry/x_fasa_p?per_page=50").await;
    assert_eq!(all.status, StatusCode::OK, "{}", all.json);
    assert_eq!(all.json["total"], 2);
    let rows = all.json["data"].as_array().unwrap();
    assert!(rows.iter().any(|r| r["created_by_jabatan"] == "Unit P"));
    assert!(rows.iter().any(|r| r["created_by_jabatan"] == "Unit Q"));
    assert!(rows.iter().all(|r| r["layak_lupus"] == false));

    let filt = sa
        .get("/api/registry/x_fasa_p?jabatan=Unit%20P&per_page=50")
        .await;
    assert_eq!(filt.status, StatusCode::OK, "{}", filt.json);
    assert_eq!(filt.json["total"], 1);
    assert_eq!(filt.json["data"][0]["created_by_jabatan"], "Unit P");

    // Pegawai diabaikan penapis jabatan (skop unit sendiri)
    let peg = a
        .get("/api/registry/x_fasa_p?jabatan=Unit%20Q&per_page=50")
        .await;
    assert_eq!(peg.status, StatusCode::OK);
    assert_eq!(peg.json["total"], 1);
    assert_eq!(peg.json["data"][0]["created_by_jabatan"], "Unit P");
}

#[sqlx::test]
async fn lupus_flag_filter_and_purge(db: PgPool) {
    let app = TestApp::new(db.clone());
    let mut sa = app.logged_in("fp2-sa@ujian.test", "SUPER_ADMIN").await;
    let mut peg = app.logged_in("fp2-peg@ujian.test", "PEGAWAI").await;

    assert_eq!(
        sa.post(
            "/api/admin/module-wizard/create",
            json!({
                "kod": "x_ret_p",
                "nama": "Retensi P",
                "roles": ["PEGAWAI", "SUPER_ADMIN"],
                "fields": [
                    { "name": "tajuk", "type": "text", "required": true, "searchable": true }
                ],
                "governance": {
                    "retention_years": 1,
                    "allow_delete": false,
                    "classification": "TERHAD"
                }
            }),
        )
        .await
        .status,
        StatusCode::OK
    );

    let fresh = peg
        .post("/api/registry/x_ret_p", json!({ "tajuk": "Baru" }))
        .await;
    assert_eq!(fresh.status, StatusCode::OK, "{}", fresh.json);
    let old = peg
        .post("/api/registry/x_ret_p", json!({ "tajuk": "Lama" }))
        .await;
    assert_eq!(old.status, StatusCode::OK, "{}", old.json);
    let old_id = old.json["id"].as_str().unwrap().to_string();

    sqlx::query("UPDATE mod_x_ret_p SET created_at = NOW() - INTERVAL '2 years' WHERE id = $1")
        .bind(uuid::Uuid::parse_str(&old_id).unwrap())
        .execute(&db)
        .await
        .unwrap();

    let list = sa.get("/api/registry/x_ret_p?lupus=1&per_page=50").await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.json);
    assert_eq!(list.json["total"], 1);
    assert_eq!(list.json["data"][0]["id"], old_id);
    assert_eq!(list.json["data"][0]["layak_lupus"], true);

    let forbid = peg.get("/api/registry/x_ret_p/retention").await;
    assert_eq!(forbid.status, StatusCode::FORBIDDEN);

    let prev = sa.get("/api/registry/x_ret_p/retention").await;
    assert_eq!(prev.status, StatusCode::OK, "{}", prev.json);
    assert_eq!(prev.json["eligible"], 1);

    let dry = sa
        .post(
            "/api/registry/x_ret_p/retention",
            json!({ "dry_run": true }),
        )
        .await;
    assert_eq!(dry.status, StatusCode::OK, "{}", dry.json);
    assert_eq!(dry.json["eligible"], 1);
    assert_eq!(dry.json["purged"], 0);

    let bad = sa
        .post(
            "/api/registry/x_ret_p/retention",
            json!({ "dry_run": false, "confirm": "NO" }),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);

    let run = sa
        .post(
            "/api/registry/x_ret_p/retention",
            json!({ "dry_run": false, "confirm": "LUPUS" }),
        )
        .await;
    assert_eq!(run.status, StatusCode::OK, "{}", run.json);
    assert_eq!(run.json["purged"], 1);

    let after = sa.get("/api/registry/x_ret_p?per_page=50").await;
    assert_eq!(after.json["total"], 1);
    assert_eq!(after.json["data"][0]["tajuk"], "Baru");

    let lupus_after = sa.get("/api/registry/x_ret_p?lupus=1").await;
    assert_eq!(lupus_after.json["total"], 0);
}
