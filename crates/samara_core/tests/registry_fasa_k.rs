//! Fasa K — Gov Gate: SoD + governance (klasifikasi / retensi).

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;

fn gov_spec() -> serde_json::Value {
    json!({
        "kod": "x_sod_k",
        "nama": "SoD K",
        "roles": ["PEGAWAI", "SUPER_ADMIN"],
        "fields": [
            { "name": "tajuk", "label": "Tajuk", "type": "text", "required": true, "searchable": true },
            { "name": "status", "label": "Status", "type": "select", "required": true, "searchable": true,
              "options": ["BARU", "DISEMAK", "DILULUSKAN"] }
        ],
        "workflow": {
            "field": "status",
            "initial": "BARU",
            "transitions": [
                { "from": "BARU", "to": ["DISEMAK", "DILULUSKAN"] },
                { "from": "DISEMAK", "to": ["DILULUSKAN"] },
                { "from": "DILULUSKAN", "to": [] }
            ]
        },
        "governance": {
            "sod": true,
            "classification": "TERHAD",
            "retention_years": 7,
            "approve_statuses": ["DILULUSKAN"]
        }
    })
}

#[sqlx::test]
async fn sod_and_lulus_gate(db: PgPool) {
    let app = TestApp::new(db);
    let mut sa = app.logged_in("fk-sa@ujian.test", "SUPER_ADMIN").await;
    let mut peg_a = app.logged_in("fk-a@ujian.test", "PEGAWAI").await;
    let mut peg_b = app.logged_in("fk-b@ujian.test", "PEGAWAI").await;
    // SoD peer perlu unit sama (Fasa N skop jabatan)
    app.set_jabatan("fk-a@ujian.test", Some("Unit Ujian")).await;
    app.set_jabatan("fk-b@ujian.test", Some("Unit Ujian")).await;

    let created = sa
        .post("/api/admin/module-wizard/create", gov_spec())
        .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.json);

    let meta = peg_a.get("/api/registry/x_sod_k/meta").await;
    assert_eq!(meta.status, StatusCode::OK);
    assert_eq!(meta.json["governance"]["sod"], true);
    assert_eq!(meta.json["governance"]["classification"], "TERHAD");

    // Cipta terus dengan status diluluskan → dipaksa BARU
    let bypass = peg_a
        .post(
            "/api/registry/x_sod_k",
            json!({ "tajuk": "Bypass", "status": "DILULUSKAN" }),
        )
        .await;
    assert_eq!(bypass.status, StatusCode::OK, "{}", bypass.json);
    assert_eq!(bypass.json["status"], "BARU");
    let id_bypass = bypass.json["id"].as_str().unwrap();

    // Penulis tanpa .lulus → 403
    let no_lulus = peg_a
        .patch(
            &format!("/api/registry/x_sod_k/{id_bypass}"),
            json!({ "status": "DILULUSKAN" }),
        )
        .await;
    assert_eq!(no_lulus.status, StatusCode::FORBIDDEN, "{}", no_lulus.json);

    // Transisi bukan kelulusan masih OK dengan .urus sahaja
    let semak = peg_a
        .patch(
            &format!("/api/registry/x_sod_k/{id_bypass}"),
            json!({ "status": "DISEMAK" }),
        )
        .await;
    assert_eq!(semak.status, StatusCode::OK, "{}", semak.json);

    app.grant_role_perm("PEGAWAI", "x_sod_k.lulus").await;

    let row = peg_a
        .post(
            "/api/registry/x_sod_k",
            json!({ "tajuk": "Mohon A", "status": "BARU" }),
        )
        .await;
    assert_eq!(row.status, StatusCode::OK, "{}", row.json);
    let id = row.json["id"].as_str().unwrap();

    // Pencipta ada .lulus tetapi SoD menghalang
    let self_approve = peg_a
        .patch(
            &format!("/api/registry/x_sod_k/{id}"),
            json!({ "status": "DILULUSKAN" }),
        )
        .await;
    assert_eq!(
        self_approve.status,
        StatusCode::BAD_REQUEST,
        "{}",
        self_approve.json
    );
    assert!(
        self_approve.json["ralat"]
            .as_str()
            .unwrap_or("")
            .to_ascii_lowercase()
            .contains("sod")
            || self_approve.json["ralat"]
                .as_str()
                .unwrap_or("")
                .contains("Pemisahan")
    );

    // Pegawai lain dengan .lulus boleh lulus
    let ok = peg_b
        .patch(
            &format!("/api/registry/x_sod_k/{id}"),
            json!({ "status": "DILULUSKAN" }),
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK, "{}", ok.json);
    assert_eq!(ok.json["status"], "DILULUSKAN");

    let letter = peg_b.get(&format!("/registry/x_sod_k/surat/{id}")).await;
    assert_eq!(letter.status, StatusCode::OK);
    assert!(letter.text.contains("TERHAD"));
    assert!(letter.text.contains("Klasifikasi"));
    assert!(letter.text.contains("7 tahun") || letter.text.contains("Tempoh simpan"));
}

#[sqlx::test]
async fn sod_off_allows_self_approve_with_lulus(db: PgPool) {
    let app = TestApp::new(db);
    let mut sa = app.logged_in("fk-sa2@ujian.test", "SUPER_ADMIN").await;
    let mut peg = app.logged_in("fk-self@ujian.test", "PEGAWAI").await;

    let mut spec = gov_spec();
    spec["kod"] = json!("x_nosod_k");
    spec["governance"]["sod"] = json!(false);
    let created = sa.post("/api/admin/module-wizard/create", spec).await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.json);

    app.grant_role_perm("PEGAWAI", "x_nosod_k.lulus").await;

    let row = peg
        .post(
            "/api/registry/x_nosod_k",
            json!({ "tajuk": "Sendiri", "status": "BARU" }),
        )
        .await;
    assert_eq!(row.status, StatusCode::OK, "{}", row.json);
    let id = row.json["id"].as_str().unwrap();

    let ok = peg
        .patch(
            &format!("/api/registry/x_nosod_k/{id}"),
            json!({ "status": "DILULUSKAN" }),
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK, "{}", ok.json);
    assert_eq!(ok.json["status"], "DILULUSKAN");
}

#[sqlx::test]
async fn preset_permohonan_has_governance(db: PgPool) {
    let app = TestApp::new(db);
    let mut sa = app.logged_in("fk-preset@ujian.test", "SUPER_ADMIN").await;
    let list = sa.get("/api/admin/module-wizard/presets").await;
    assert_eq!(list.status, StatusCode::OK);
    let p = list.json["presets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "permohonan")
        .unwrap();
    assert_eq!(p["spec"]["governance"]["sod"], true);
    assert_eq!(p["spec"]["governance"]["classification"], "TERHAD");
}
