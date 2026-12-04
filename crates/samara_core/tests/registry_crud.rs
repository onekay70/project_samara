//! Module Registry: shared CRUD, peranan, soft-delete, audit.

mod common;

use axum::http::StatusCode;
use common::*;
use samara_core::services::module_registry::{
    generate_migration_sql, validate_spec, ModuleJsonSpec,
};
use serde_json::json;
use sqlx::PgPool;

async fn seed_demo_module(db: &PgPool) {
    let raw = include_str!("../../samara_cli/fixtures/demo_rekod.json");
    let spec: ModuleJsonSpec = serde_json::from_str(raw).expect("fixture json");
    let spec = validate_spec(spec).expect("validate");
    let sql = generate_migration_sql(&spec).expect("ddl");
    sqlx::raw_sql(&sql)
        .execute(db)
        .await
        .unwrap_or_else(|e| panic!("seed demo_rekod gagal: {e}\n---\n{sql}\n---"));
}

#[sqlx::test]
async fn registry_crud_owned_roles_and_soft_delete(db: PgPool) {
    seed_demo_module(&db).await;

    let app = TestApp::new(db.clone());
    let mut staf = app.logged_in("pegawai-reg@ujian.test", "PEGAWAI").await;
    let mut luar = app
        .logged_in("luar-reg@ujian.test", "PENGGUNA_LUARAN")
        .await;

    // Meta
    let meta = staf.get("/api/registry/demo_rekod/meta").await;
    assert_eq!(meta.status, StatusCode::OK, "{}", meta.json);
    assert_eq!(meta.json["kod"], "demo_rekod");
    assert!(meta.json["fields"].as_array().unwrap().len() >= 4);

    // Luaran ditolak (bukan dalam roles)
    let forbid = luar.get("/api/registry/demo_rekod/meta").await;
    assert_eq!(forbid.status, StatusCode::FORBIDDEN, "{}", forbid.json);

    // Create
    let created = staf
        .post(
            "/api/registry/demo_rekod",
            json!({
                "tajuk": "Rekod Ujian",
                "jumlah": "12.50",
                "kuantiti": 3,
                "aktif": true,
                "tarikh": "2026-12-04",
                "status": "BARU"
            }),
        )
        .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.json);
    let id = created.json["id"].as_str().expect("id");
    assert_eq!(created.json["tajuk"], "Rekod Ujian");

    // List + carian
    let list = staf.get("/api/registry/demo_rekod?q=Ujian").await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.json);
    assert_eq!(list.json["total"], 1);

    // Get
    let one = staf.get(&format!("/api/registry/demo_rekod/{id}")).await;
    assert_eq!(one.status, StatusCode::OK);
    assert_eq!(one.json["status"], "BARU");

    // Update
    let upd = staf
        .patch(
            &format!("/api/registry/demo_rekod/{id}"),
            json!({ "status": "SELESAI", "tajuk": "Rekod Ujian 2" }),
        )
        .await;
    assert_eq!(upd.status, StatusCode::OK, "{}", upd.json);
    assert_eq!(upd.json["status"], "SELESAI");

    // Soft-delete
    let del = staf
        .send(
            axum::http::Method::DELETE,
            &format!("/api/registry/demo_rekod/{id}"),
            None,
        )
        .await;
    assert_eq!(del.status, StatusCode::OK, "{}", del.json);

    let gone = staf.get(&format!("/api/registry/demo_rekod/{id}")).await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);

    let list2 = staf.get("/api/registry/demo_rekod").await;
    assert_eq!(list2.json["total"], 0);

    // Audit trail
    let (n,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM audit_trails WHERE module = 'demo_rekod' AND action IN ('CREATE','UPDATE','DELETE')",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert!(n >= 3, "audit rows={n}");

    // Disable module → NotFound
    sqlx::query("UPDATE app_modules SET is_enabled = FALSE WHERE kod = 'demo_rekod'")
        .execute(&db)
        .await
        .unwrap();
    let disabled = staf.get("/api/registry/demo_rekod/meta").await;
    assert_eq!(disabled.status, StatusCode::NOT_FOUND);
}
