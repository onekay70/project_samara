//! Ujian Portal CMS: tetapan, sosial, halaman, sitemap/robots.

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test]
async fn public_settings_bundle_shape(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    let r = c.get("/api/portal/settings").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    assert!(r.json["settings"]["hero_title"].as_str().unwrap().len() > 2);
    assert!(r.json["social"].is_array());
    assert!(r.json["footer_pages"].is_array());
}

#[sqlx::test]
async fn social_and_cms_flow(db: PgPool) {
    let app = TestApp::new(db);
    let mut sa = app.logged_in("sa-cms@ujian.test", "SUPER_ADMIN").await;
    let mut luar = app
        .logged_in("luar-cms@ujian.test", "PENGGUNA_LUARAN")
        .await;

    assert_eq!(
        luar.post(
            "/api/admin/portal-social",
            json!({
                "label": "X", "url": "https://x.test",
            })
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );

    let social = sa
        .post(
            "/api/admin/portal-social",
            json!({
                "label": "Facebook",
                "url": "https://facebook.com/samara",
                "icon": "📘",
                "sort_order": 1,
            }),
        )
        .await;
    assert_eq!(social.status, StatusCode::CREATED, "{}", social.json);
    let sid = social.json["id"].as_str().unwrap().to_string();

    let patch_set = sa
        .patch(
            "/api/admin/portal-settings",
            json!({
                "hero_title": "Portal Ujian CMS",
                "meta_description": "SEO ujian",
            }),
        )
        .await;
    assert_eq!(patch_set.status, StatusCode::OK, "{}", patch_set.json);
    assert_eq!(patch_set.json["hero_title"], "Portal Ujian CMS");

    let pub_set = luar.get("/api/portal/settings").await;
    assert_eq!(pub_set.json["settings"]["hero_title"], "Portal Ujian CMS");
    assert!(pub_set.json["social"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["label"] == "Facebook"));

    let page = sa
        .post(
            "/api/admin/halaman",
            json!({
                "slug": "tentang-ujian",
                "title": "Tentang Ujian",
                "body": "Kandungan ujian.\nBaris dua.",
                "is_published": false,
                "show_in_footer": true,
            }),
        )
        .await;
    assert_eq!(page.status, StatusCode::CREATED, "{}", page.json);
    let pid = page.json["id"].as_str().unwrap().to_string();
    assert_eq!(
        luar.get("/api/halaman/tentang-ujian").await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        luar.get("/halaman/tentang-ujian").await.status,
        StatusCode::NOT_FOUND
    );

    let pub_ok = sa
        .patch(
            &format!("/api/admin/halaman/{pid}"),
            json!({
                "is_published": true,
            }),
        )
        .await;
    assert_eq!(pub_ok.status, StatusCode::OK, "{}", pub_ok.json);

    let html = luar.get("/halaman/tentang-ujian").await;
    assert_eq!(html.status, StatusCode::OK);
    assert!(html.text.contains("Tentang Ujian"), "{}", html.text);

    let foot = luar.get("/api/portal/settings").await;
    assert!(foot.json["footer_pages"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["slug"] == "tentang-ujian"));

    assert_eq!(
        sa.post(
            "/api/admin/halaman",
            json!({
                "slug": "login", "title": "Bad", "body": "x",
            })
        )
        .await
        .status,
        StatusCode::BAD_REQUEST
    );

    let sm = luar.get("/sitemap.xml").await;
    assert_eq!(sm.status, StatusCode::OK);
    assert!(sm.text.contains("/halaman/tentang-ujian"), "{}", sm.text);
    assert!(sm.text.contains("/login"));

    let rb = luar.get("/robots.txt").await;
    assert_eq!(rb.status, StatusCode::OK);
    assert!(rb.text.contains("Disallow: /admin"));
    assert!(rb.text.contains("Sitemap:"));

    let del = sa
        .send(
            Method::DELETE,
            &format!("/api/admin/portal-social/{sid}"),
            None,
        )
        .await;
    assert_eq!(del.status, StatusCode::NO_CONTENT);
}
