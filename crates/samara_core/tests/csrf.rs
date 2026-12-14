//! Ujian integrasi perlindungan CSRF (semakan Origin / Sec-Fetch-Site).

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::json;
use sqlx::PgPool;

const HOST: (&str, &str) = ("host", "samara.test");

#[sqlx::test]
async fn cross_origin_state_changes_are_rejected(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.logged_in("csrf@ujian.test", "PENGGUNA_LUARAN").await;
    let body = json!({ "nama_penuh": "Diubah Penyerang" });

    for origin in [
        "https://evil.example",
        "null",
        "http://samara.test.evil.example",
    ] {
        let r = c
            .send_with(
                Method::PATCH,
                "/api/auth/profile",
                Some(body.clone()),
                &[HOST, ("origin", origin)],
            )
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "Origin: {origin}");
    }
    // Sec-Fetch-Site merentas-asal tanpa Origin
    for site in ["cross-site", "same-site"] {
        let r = c
            .send_with(
                Method::PATCH,
                "/api/auth/profile",
                Some(body.clone()),
                &[HOST, ("sec-fetch-site", site)],
            )
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "Sec-Fetch-Site: {site}");
    }
    // Semua jenis kaedah yang mengubah data dilindungi
    for m in [Method::POST, Method::DELETE] {
        let r = c
            .send_with(
                m.clone(),
                "/api/auth/logout",
                None,
                &[HOST, ("origin", "https://evil.example")],
            )
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{m}");
    }

    // Data tidak berubah, sesi tidak ditamatkan oleh serangan
    let p = c.get("/api/auth/profile").await;
    assert_eq!(p.status, StatusCode::OK);
    assert_ne!(p.json["nama_penuh"], "Diubah Penyerang");
}

#[sqlx::test]
async fn same_origin_and_non_browser_requests_pass(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.logged_in("ok@ujian.test", "PENGGUNA_LUARAN").await;
    let body = json!({ "nama_penuh": "Nama Sah" });

    // Origin sama dengan Host
    let r = c
        .send_with(
            Method::PATCH,
            "/api/auth/profile",
            Some(body.clone()),
            &[HOST, ("origin", "https://samara.test")],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    // Origin = ALLOWED_ORIGIN walaupun Host berbeza (di belakang proxy)
    let r = c
        .send_with(
            Method::PATCH,
            "/api/auth/profile",
            Some(body.clone()),
            &[("host", "10.0.0.5:3500"), ("origin", "http://localhost")],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    // Sec-Fetch-Site same-origin / none
    for site in ["same-origin", "none"] {
        let r = c
            .send_with(
                Method::PATCH,
                "/api/auth/profile",
                Some(body.clone()),
                &[HOST, ("sec-fetch-site", site)],
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "Sec-Fetch-Site: {site}");
    }
    // Klien bukan pelayar (tiada Origin / Sec-Fetch-Site)
    assert_eq!(
        c.patch("/api/auth/profile", body).await.status,
        StatusCode::OK
    );
}

#[sqlx::test]
async fn safe_methods_are_not_checked(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    let r = c
        .send_with(
            Method::GET,
            "/api/lookup/negeri",
            None,
            &[HOST, ("origin", "https://evil.example")],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
}

#[sqlx::test]
async fn cross_origin_login_and_register_rejected_before_any_work(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    let (token, answer) = c.captcha().await;

    let r = c
        .send_with(
            Method::POST,
            "/api/auth/register",
            Some(json!({
                "nama_penuh": "Ahmad Ujian", "emel": "csrf2@ujian.test", "no_kp": "900101145566",
                "captcha_token": token, "captcha_answer": answer,
            })),
            &[HOST, ("origin", "https://evil.example")],
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(n, 0);

    // CAPTCHA tidak dibakar oleh permintaan yang ditolak CSRF → boleh digunakan dari asal sah
    let r = c
        .send_with(
            Method::POST,
            "/api/auth/register",
            Some(json!({
                "nama_penuh": "Ahmad Ujian", "emel": "csrf2@ujian.test", "no_kp": "900101145566",
                "captcha_token": token, "captcha_answer": answer,
            })),
            &[HOST, ("origin", "https://samara.test")],
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);
}
