//! Ujian integrasi stor sesi PostgreSQL.

mod common;

use axum::http::StatusCode;
use common::*;
use samara_core::app::DEFAULT_SESSION_COOKIE;
use samara_core::services::session_store::purge_expired;
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::PgPool;

/// Kunci baris dalam `sessions` bagi nilai kuki tertentu.
fn db_key(cookie: &str) -> String {
    hex::encode(Sha256::digest(cookie.as_bytes()))
}

async fn row_exists(db: &PgPool, cookie: &str) -> bool {
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM sessions WHERE id = $1)")
        .bind(db_key(cookie))
        .fetch_one(db)
        .await
        .unwrap()
}

#[sqlx::test]
async fn session_survives_server_restart(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.logged_in("kekal@ujian.test", "PENGGUNA_LUARAN").await;
    assert_eq!(c.get("/api/auth/me").await.status, StatusCode::OK);

    // "Restart": aplikasi baharu, memori kosong, DB sama
    let app2 = app.restart();
    c.attach(&app2);
    let me = c.get("/api/auth/me").await;
    assert_eq!(
        me.status,
        StatusCode::OK,
        "sesi mesti kekal selepas restart"
    );
    assert_eq!(me.json["nama_penuh"], "Pengguna kekal@ujian.test");
}

#[sqlx::test]
async fn session_id_is_stored_hashed_not_plaintext(db: PgPool) {
    let app = TestApp::new(db);
    let c = app.logged_in("hash@ujian.test", "PENGGUNA_LUARAN").await;
    let sid = c.cookie(DEFAULT_SESSION_COOKIE).expect("kuki sesi");

    let plain: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM sessions WHERE id = $1)")
        .bind(&sid)
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert!(!plain, "ID sesi mentah tidak boleh ada dalam DB");
    assert!(
        row_exists(&app.db, &sid).await,
        "baris dengan kunci SHA-256 mesti wujud"
    );

    // Data sesi mengandungi identiti pengguna tetapi bukan kata laluan
    let (data,): (String,) = sqlx::query_as("SELECT data::text FROM sessions WHERE id = $1")
        .bind(db_key(&sid))
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert!(data.contains("user_id"));
    assert!(!data.contains(STRONG_PW) && !data.contains("kata_laluan"));
}

#[sqlx::test]
async fn logout_deletes_session_row(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.logged_in("keluar@ujian.test", "PENGGUNA_LUARAN").await;
    let sid = c.cookie(DEFAULT_SESSION_COOKIE).unwrap();
    assert!(row_exists(&app.db, &sid).await);

    assert_eq!(
        c.post("/api/auth/logout", json!({})).await.status,
        StatusCode::OK
    );
    assert!(
        !row_exists(&app.db, &sid).await,
        "baris sesi mesti dipadam semasa log keluar"
    );

    // Kuki lama yang dicuri tidak lagi berfungsi
    let mut thief = app.client();
    thief.attach(&app);
    // (cookie jar pencuri diisi secara manual melalui permintaan dengan kuki lama)
    let r = thief
        .send_with(
            axum::http::Method::GET,
            "/api/auth/me",
            None,
            &[("cookie", &format!("{DEFAULT_SESSION_COOKIE}={sid}"))],
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn login_issues_a_stored_session_with_hardened_cookie(db: PgPool) {
    let app = TestApp::new(db);
    app.make_user("putar@ujian.test", STRONG_PW, "PENGGUNA_LUARAN", false)
        .await;
    let mut c = app.client();

    let r = c.login("putar@ujian.test", STRONG_PW).await;
    assert_eq!(r.status, StatusCode::OK);
    let sid = c
        .cookie(DEFAULT_SESSION_COOKIE)
        .expect("kuki selepas login");
    assert!(row_exists(&app.db, &sid).await);

    let cookie = r
        .headers
        .get_all("set-cookie")
        .iter()
        .map(|v| v.to_str().unwrap())
        .find(|v| v.starts_with(&format!("{DEFAULT_SESSION_COOKIE}=")))
        .unwrap()
        .to_string();
    assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Lax"));
    assert_eq!(sid.len(), 22, "ID sesi 128-bit (base64 tanpa padding)");
}

#[sqlx::test]
async fn expired_sessions_are_rejected_and_purged(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.logged_in("tamat@ujian.test", "PENGGUNA_LUARAN").await;
    let sid = c.cookie(DEFAULT_SESSION_COOKIE).unwrap();
    assert_eq!(c.get("/api/auth/me").await.status, StatusCode::OK);

    sqlx::query("UPDATE sessions SET expiry_date = NOW() - INTERVAL '1 minute' WHERE id = $1")
        .bind(db_key(&sid))
        .execute(&app.db)
        .await
        .unwrap();
    assert_eq!(
        c.get("/api/auth/me").await.status,
        StatusCode::UNAUTHORIZED,
        "sesi tamat tempoh mesti ditolak walaupun baris masih ada"
    );

    assert!(row_exists(&app.db, &sid).await, "belum dibersihkan");
    let n = purge_expired(&app.db).await.unwrap();
    assert!(n >= 1);
    assert!(
        !row_exists(&app.db, &sid).await,
        "pembersihan mesti membuang sesi tamat"
    );
}

#[sqlx::test]
async fn purge_keeps_active_sessions(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.logged_in("aktif@ujian.test", "PENGGUNA_LUARAN").await;
    purge_expired(&app.db).await.unwrap();
    assert_eq!(c.get("/api/auth/me").await.status, StatusCode::OK);
}

#[sqlx::test]
async fn forged_or_garbage_cookies_are_unauthorized_not_errors(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    for cookie in [
        format!("{DEFAULT_SESSION_COOKIE}=AAAAAAAAAAAAAAAAAAAAAA"), // format sah, tiada dalam DB
        format!("{DEFAULT_SESSION_COOKIE}=bukan-base64!!"),         // format tak sah
        format!("{DEFAULT_SESSION_COOKIE}="),                       // kosong
        format!("{DEFAULT_SESSION_COOKIE}=' OR 1=1 --"),            // cubaan injeksi
    ] {
        let r = c
            .send_with(
                axum::http::Method::GET,
                "/api/auth/me",
                None,
                &[("cookie", cookie.as_str())],
            )
            .await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "kuki: {cookie}");
    }
}

#[sqlx::test]
async fn independent_sessions_per_client_and_per_user(db: PgPool) {
    let app = TestApp::new(db);
    let mut a = app.logged_in("a@ujian.test", "PENGGUNA_LUARAN").await;
    let mut b = app.logged_in("b@ujian.test", "SUPER_ADMIN").await;

    assert_eq!(a.get("/api/auth/me").await.json["role"], "PENGGUNA_LUARAN");
    assert_eq!(b.get("/api/auth/me").await.json["role"], "SUPER_ADMIN");
    assert_ne!(
        a.cookie(DEFAULT_SESSION_COOKIE),
        b.cookie(DEFAULT_SESSION_COOKIE)
    );

    // Log keluar satu tidak menjejas yang lain
    a.post("/api/auth/logout", json!({})).await;
    assert_eq!(a.get("/api/auth/me").await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(b.get("/api/auth/me").await.status, StatusCode::OK);
}

#[sqlx::test]
async fn session_updates_are_persisted(db: PgPool) {
    // Tukar kata laluan mengemas kini session_version dalam sesi → mesti tersimpan dalam DB
    // supaya sesi kekal sah selepas restart.
    let app = TestApp::new(db);
    let mut c = app.logged_in("kemas@ujian.test", "PENGGUNA_LUARAN").await;
    let r = c
        .post(
            "/api/auth/change-password",
            json!({
        "kata_laluan_lama": STRONG_PW, "kata_laluan_baharu": "Baharu#Kukuh9876" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);

    let app2 = app.restart();
    c.attach(&app2);
    assert_eq!(
        c.get("/api/auth/me").await.status,
        StatusCode::OK,
        "versi sesi baharu mesti tersimpan dalam DB"
    );
}
