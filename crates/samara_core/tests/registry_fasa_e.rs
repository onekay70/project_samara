//! Fasa E — medan textarea/url/lookup + workflow status.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;

fn spec_with_workflow() -> serde_json::Value {
    json!({
        "kod": "x_aduan_mini",
        "nama": "Aduan Mini",
        "roles": ["PEGAWAI", "SUPER_ADMIN"],
        "fields": [
            { "name": "tajuk", "type": "text", "required": true, "searchable": true },
            { "name": "catatan", "type": "textarea", "required": false },
            { "name": "pautan", "type": "url", "required": false },
            { "name": "negeri_kod", "type": "lookup", "required": false, "lookup": "negeri" },
            {
              "name": "status", "type": "select", "required": true,
              "options": ["BARU", "DALAM_PROSES", "SELESAI", "BATAL"]
            }
        ],
        "workflow": {
            "field": "status",
            "initial": "BARU",
            "transitions": [
                { "from": "BARU", "to": ["DALAM_PROSES", "BATAL"] },
                { "from": "DALAM_PROSES", "to": ["SELESAI", "BATAL"] },
                { "from": "SELESAI", "to": [] },
                { "from": "BATAL", "to": [] }
            ]
        }
    })
}

#[sqlx::test]
async fn workflow_and_rich_fields(db: PgPool) {
    let app = TestApp::new(db);
    let mut sa = app.logged_in("fe-sa@ujian.test", "SUPER_ADMIN").await;
    let mut peg = app.logged_in("fe-peg@ujian.test", "PEGAWAI").await;

    let created = sa
        .post("/api/admin/module-wizard/create", spec_with_workflow())
        .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.json);

    let meta = peg.get("/api/registry/x_aduan_mini/meta").await;
    assert_eq!(meta.status, StatusCode::OK, "{}", meta.json);
    assert_eq!(meta.json["workflow"]["initial"], "BARU");

    // Create tanpa status → initial BARU
    let row = peg
        .post(
            "/api/registry/x_aduan_mini",
            json!({
                "tajuk": "Paip bocor",
                "catatan": "Tingkat 2",
                "pautan": "https://example.gov.my/fail.pdf"
            }),
        )
        .await;
    assert_eq!(row.status, StatusCode::OK, "{}", row.json);
    assert_eq!(row.json["status"], "BARU");
    let id = row.json["id"].as_str().unwrap();

    // Transisi haram: BARU → SELESAI
    let bad = peg
        .patch(
            &format!("/api/registry/x_aduan_mini/{id}"),
            json!({ "status": "SELESAI" }),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{}", bad.json);

    // Transisi sah: BARU → DALAM_PROSES → SELESAI
    let ok1 = peg
        .patch(
            &format!("/api/registry/x_aduan_mini/{id}"),
            json!({ "status": "DALAM_PROSES" }),
        )
        .await;
    assert_eq!(ok1.status, StatusCode::OK, "{}", ok1.json);
    let ok2 = peg
        .patch(
            &format!("/api/registry/x_aduan_mini/{id}"),
            json!({ "status": "SELESAI" }),
        )
        .await;
    assert_eq!(ok2.status, StatusCode::OK, "{}", ok2.json);

    // URL javascript ditolak
    let evil = peg
        .post(
            "/api/registry/x_aduan_mini",
            json!({
                "tajuk": "X",
                "pautan": "javascript:alert(1)"
            }),
        )
        .await;
    assert_eq!(evil.status, StatusCode::BAD_REQUEST, "{}", evil.json);
}

#[test]
fn workflow_transition_helper() {
    use samara_core::services::module_registry::{
        assert_workflow_transition, WorkflowSpec, WorkflowTransition,
    };
    let wf = WorkflowSpec {
        field: "status".into(),
        initial: "BARU".into(),
        transitions: vec![WorkflowTransition {
            from: "BARU".into(),
            to: vec!["OK".into()],
        }],
    };
    assert!(assert_workflow_transition(&wf, "BARU", "OK").is_ok());
    assert!(assert_workflow_transition(&wf, "BARU", "NOPE").is_err());
}
