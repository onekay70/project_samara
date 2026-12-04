//! Fasa F — lookup bandar hierarki, checklist post-scaffold, cetak.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;

fn spec_geo() -> serde_json::Value {
    json!({
        "kod": "x_geo_mini",
        "nama": "Geo Mini",
        "roles": ["PEGAWAI", "SUPER_ADMIN"],
        "fields": [
            { "name": "tajuk", "type": "text", "required": true },
            { "name": "negeri_kod", "type": "lookup", "required": true, "lookup": "negeri" },
            {
              "name": "bandar_kod", "type": "lookup", "required": true,
              "lookup": "bandar", "lookup_parent": "negeri_kod"
            }
        ]
    })
}

#[sqlx::test]
async fn hierarchical_lookup_and_checklist(db: PgPool) {
    // Pastikan ada sekurang-kurangnya satu negeri+bandar aktif
    let negeri: Option<(String,)> =
        sqlx::query_as("SELECT kod FROM ref_negeri WHERE is_active = TRUE ORDER BY kod LIMIT 1")
            .fetch_optional(&db)
            .await
            .unwrap();
    let Some((negeri_kod,)) = negeri else {
        // DB ujian tanpa seed rujukan — skip soft
        return;
    };
    let bandar: Option<(String,)> = sqlx::query_as(
        "SELECT kod FROM ref_bandar WHERE negeri_kod = $1 AND is_active = TRUE ORDER BY kod LIMIT 1",
    )
    .bind(&negeri_kod)
    .fetch_optional(&db)
    .await
    .unwrap();
    let Some((bandar_kod,)) = bandar else {
        return;
    };

    let app = TestApp::new(db.clone());
    let mut sa = app.logged_in("ff-sa@ujian.test", "SUPER_ADMIN").await;
    let mut peg = app.logged_in("ff-peg@ujian.test", "PEGAWAI").await;

    let created = sa.post("/api/admin/module-wizard/create", spec_geo()).await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.json);
    assert_eq!(created.json["checklist"]["ok"], true);
    assert!(created.json["print_url"]
        .as_str()
        .unwrap_or("")
        .ends_with("/cetak"));

    let chk = sa
        .get("/api/admin/module-wizard/x_geo_mini/checklist")
        .await;
    assert_eq!(chk.status, StatusCode::OK, "{}", chk.json);
    assert_eq!(chk.json["ok"], true);

    // Bandar salah negeri → 400
    let bad = peg
        .post(
            "/api/registry/x_geo_mini",
            json!({
                "tajuk": "X",
                "negeri_kod": negeri_kod,
                "bandar_kod": "___tiada___"
            }),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{}", bad.json);

    let ok = peg
        .post(
            "/api/registry/x_geo_mini",
            json!({
                "tajuk": "Lokasi",
                "negeri_kod": negeri_kod,
                "bandar_kod": bandar_kod
            }),
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK, "{}", ok.json);

    let print = peg.get("/registry/x_geo_mini/cetak").await;
    assert_eq!(print.status, StatusCode::OK);
    assert!(print.text.contains("Cetak") || print.text.contains("cetak"));
}

#[sqlx::test]
async fn bandar_requires_parent_in_spec(db: PgPool) {
    let app = TestApp::new(db);
    let mut sa = app.logged_in("ff-spec@ujian.test", "SUPER_ADMIN").await;
    let r = sa
        .post(
            "/api/admin/module-wizard/preview",
            json!({
                "kod": "x_bad_bandar",
                "nama": "Bad",
                "roles": ["PEGAWAI"],
                "fields": [
                    { "name": "bandar_kod", "type": "lookup", "lookup": "bandar" }
                ]
            }),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.json);
}
