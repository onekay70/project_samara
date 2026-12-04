//! Fasa G — daerah/mukim cascade, eksport CSV, surat rekod.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;

fn spec_full_geo() -> serde_json::Value {
    json!({
        "kod": "x_geo_full",
        "nama": "Geo Penuh",
        "roles": ["PEGAWAI", "SUPER_ADMIN"],
        "fields": [
            { "name": "tajuk", "type": "text", "required": true, "searchable": true },
            { "name": "negeri_kod", "type": "lookup", "required": true, "lookup": "negeri" },
            { "name": "bandar_kod", "type": "lookup", "required": true, "lookup": "bandar", "lookup_parent": "negeri_kod" },
            { "name": "daerah_kod", "type": "lookup", "required": false, "lookup": "daerah", "lookup_parent": "bandar_kod" },
            { "name": "mukim_kod", "type": "lookup", "required": false, "lookup": "mukim", "lookup_parent": "daerah_kod" }
        ]
    })
}

#[sqlx::test]
async fn csv_export_and_letter(db: PgPool) {
    let app = TestApp::new(db.clone());
    let mut sa = app.logged_in("fg-sa@ujian.test", "SUPER_ADMIN").await;
    let mut peg = app.logged_in("fg-peg@ujian.test", "PEGAWAI").await;

    let created = sa
        .post("/api/admin/module-wizard/create", spec_full_geo())
        .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.json);
    assert!(
        created.json["export_url"]
            .as_str()
            .unwrap_or("")
            .contains("export.csv")
    );

    // Ambil pasangan negeri/bandar sah
    let pair: Option<(String, String)> = sqlx::query_as(
        "SELECT n.kod, b.kod FROM ref_negeri n
         JOIN ref_bandar b ON b.negeri_kod = n.kod AND b.is_active
         WHERE n.is_active ORDER BY n.kod, b.kod LIMIT 1",
    )
    .fetch_optional(&db)
    .await
    .unwrap();
    let Some((negeri, bandar)) = pair else {
        return;
    };

    let row = peg
        .post(
            "/api/registry/x_geo_full",
            json!({
                "tajuk": "Tapak A",
                "negeri_kod": negeri,
                "bandar_kod": bandar
            }),
        )
        .await;
    assert_eq!(row.status, StatusCode::OK, "{}", row.json);
    let id = row.json["id"].as_str().unwrap();

    let csv = peg.get("/api/registry/x_geo_full/export.csv").await;
    assert_eq!(csv.status, StatusCode::OK, "{}", csv.text);
    let ct = csv
        .headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(ct.contains("text/csv"), "ct={ct}");
    assert!(csv.text.contains("Tapak A") || csv.text.contains("tajuk"));

    let letter = peg.get(&format!("/registry/x_geo_full/surat/{id}")).await;
    assert_eq!(letter.status, StatusCode::OK);
    assert!(letter.text.contains("Surat") || letter.text.contains("surat"));

    // Daerah tanpa parent bandar sepadan → 400 jika daerah diisi
    let daerah: Option<(String,)> =
        sqlx::query_as("SELECT kod FROM ref_daerah WHERE bandar_kod = $1 AND is_active LIMIT 1")
            .bind(&bandar)
            .fetch_optional(&db)
            .await
            .unwrap();
    if let Some((daerah_kod,)) = daerah {
        let ok_d = peg
            .patch(
                &format!("/api/registry/x_geo_full/{id}"),
                json!({ "daerah_kod": daerah_kod }),
            )
            .await;
        assert_eq!(ok_d.status, StatusCode::OK, "{}", ok_d.json);

        let bad_d = peg
            .patch(
                &format!("/api/registry/x_geo_full/{id}"),
                json!({ "daerah_kod": "___tiada___" }),
            )
            .await;
        assert_eq!(bad_d.status, StatusCode::BAD_REQUEST, "{}", bad_d.json);
    }
}

#[sqlx::test]
async fn daerah_requires_parent_in_spec(db: PgPool) {
    let app = TestApp::new(db);
    let mut sa = app.logged_in("fg-spec@ujian.test", "SUPER_ADMIN").await;
    let r = sa
        .post(
            "/api/admin/module-wizard/preview",
            json!({
                "kod": "x_bad_daerah",
                "nama": "Bad",
                "roles": ["PEGAWAI"],
                "fields": [
                    { "name": "daerah_kod", "type": "lookup", "lookup": "daerah" }
                ]
            }),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.json);
}
