//! Ujian integrasi aliran pengesahan: CAPTCHA, login, lockout, tukar kata laluan,
//! lupa kata laluan dan sesi. Setiap ujian mendapat DB Postgres yang bersih
//! (`#[sqlx::test]` + migrasi) dan aplikasi sebenar melalui `build_app`.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;

const MSG_UNIFORM_FRAGMENT: &str = "Emel atau kata laluan salah";

// ---------------------------------------------------------------------
//  CAPTCHA
// ---------------------------------------------------------------------
#[sqlx::test]
async fn login_requires_valid_captcha(db: PgPool) {
    let app = TestApp::new(db);
    app.make_user("a@ujian.test", STRONG_PW, "PENGGUNA_LUARAN", false)
        .await;
    let mut c = app.client();

    // Tiada CAPTCHA langsung
    let r = c
        .post(
            "/api/auth/login",
            json!({ "emel": "a@ujian.test", "kata_laluan": STRONG_PW }),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert!(r.ralat().contains("CAPTCHA"), "{}", r.ralat());

    // Jawapan salah
    let (token, answer) = c.captcha().await;
    let r = c
        .post(
            "/api/auth/login",
            json!({
                "emel": "a@ujian.test", "kata_laluan": STRONG_PW,
                "captcha_token": token, "captcha_answer": answer + 1,
            }),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert!(r.ralat().contains("CAPTCHA"));

    // Token palsu
    let r = c
        .post(
            "/api/auth/login",
            json!({
                "emel": "a@ujian.test", "kata_laluan": STRONG_PW,
                "captcha_token": "bukan-token", "captcha_answer": 3,
            }),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);

    // Tiada sesi dicipta daripada percubaan di atas
    assert_eq!(c.get("/api/auth/me").await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn captcha_token_is_single_use(db: PgPool) {
    let app = TestApp::new(db);
    app.make_user("b@ujian.test", STRONG_PW, "PENGGUNA_LUARAN", false)
        .await;
    let mut c = app.client();

    let (token, answer) = c.captcha().await;
    // Percubaan pertama (kata laluan salah) membakar token
    let r = c
        .post(
            "/api/auth/login",
            json!({
                "emel": "b@ujian.test", "kata_laluan": "Salah#12345",
                "captcha_token": token, "captcha_answer": answer,
            }),
        )
        .await;
    assert!(r.ralat().contains(MSG_UNIFORM_FRAGMENT));

    // Guna semula token yang sama dengan kata laluan betul → ditolak kerana CAPTCHA
    let r = c
        .post(
            "/api/auth/login",
            json!({
                "emel": "b@ujian.test", "kata_laluan": STRONG_PW,
                "captcha_token": token, "captcha_answer": answer,
            }),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert!(r.ralat().contains("CAPTCHA"));
}

// ---------------------------------------------------------------------
//  Login
// ---------------------------------------------------------------------
#[sqlx::test]
async fn successful_login_creates_session_and_redirects_by_role(db: PgPool) {
    let app = TestApp::new(db);
    app.make_user("ext@ujian.test", STRONG_PW, "PENGGUNA_LUARAN", false)
        .await;
    app.make_user("adm@ujian.test", STRONG_PW, "SUPER_ADMIN", false)
        .await;

    let (mut c, r) = app.login_as("ext@ujian.test", STRONG_PW).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["redirect"], "/portal/dashboard");
    assert_eq!(r.json["must_change_password"], false);
    let me = c.get("/api/auth/me").await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.json["role"], "PENGGUNA_LUARAN");

    let (_, r) = app.login_as("adm@ujian.test", STRONG_PW).await;
    assert_eq!(r.json["redirect"], "/admin/dashboard");
}

#[sqlx::test]
async fn login_failure_messages_are_uniform(db: PgPool) {
    let app = TestApp::new(db);
    app.make_user("ada@ujian.test", STRONG_PW, "PENGGUNA_LUARAN", false)
        .await;
    let mut c = app.client();

    let unknown = c.login("tiada@ujian.test", STRONG_PW).await;
    let wrong = c.login("ada@ujian.test", "Salah#12345").await;

    assert_eq!(unknown.status, StatusCode::BAD_REQUEST);
    assert_eq!(wrong.status, unknown.status);
    assert_eq!(
        wrong.json, unknown.json,
        "mesej mesti sama supaya akaun tak boleh dienumerasi"
    );
}

#[sqlx::test]
async fn account_locks_after_five_failures(db: PgPool) {
    let app = TestApp::new(db);
    let id = app
        .make_user("kunci@ujian.test", STRONG_PW, "PENGGUNA_LUARAN", false)
        .await;
    let mut c = app.client();

    let results = tokio::join!(
        app.login_as("kunci@ujian.test", "Salah#12345"),
        app.login_as("kunci@ujian.test", "Salah#12345"),
        app.login_as("kunci@ujian.test", "Salah#12345"),
        app.login_as("kunci@ujian.test", "Salah#12345"),
        app.login_as("kunci@ujian.test", "Salah#12345"),
    );
    for (_, response) in [results.0, results.1, results.2, results.3, results.4] {
        assert_eq!(response.status, StatusCode::BAD_REQUEST);
    }

    let (attempts, locked): (i32, bool) =
        sqlx::query_as("SELECT failed_attempts, locked_until IS NOT NULL FROM users WHERE id = $1")
            .bind(id)
            .fetch_one(&app.db)
            .await
            .unwrap();
    assert_eq!(attempts, 5);
    assert!(locked, "akaun patut dikunci selepas 5 kegagalan");

    // Kata laluan BETUL pun ditolak semasa dikunci — dengan mesej yang sama
    let r = c.login("kunci@ujian.test", STRONG_PW).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert!(r.ralat().contains(MSG_UNIFORM_FRAGMENT));
    assert_eq!(c.get("/api/auth/me").await.status, StatusCode::UNAUTHORIZED);

    // Simulasi kunci tamat → boleh log masuk semula dan kaunter ditetapkan semula
    sqlx::query("UPDATE users SET locked_until = NOW() - INTERVAL '1 minute' WHERE id = $1")
        .bind(id)
        .execute(&app.db)
        .await
        .unwrap();
    let r = c.login("kunci@ujian.test", STRONG_PW).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    let (attempts,): (i32,) = sqlx::query_as("SELECT failed_attempts FROM users WHERE id = $1")
        .bind(id)
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(attempts, 0);
}

#[sqlx::test]
async fn login_rate_limited_per_ip(db: PgPool) {
    let app = TestApp::with_limits(db, Limits::production());
    let mut c = app.client();
    let mut codes = vec![];
    for _ in 0..11 {
        // Sengaja tanpa CAPTCHA — had kadar dikira sebelum handler
        let r = c
            .post(
                "/api/auth/login",
                json!({ "emel": "x@y.z", "kata_laluan": "x" }),
            )
            .await;
        codes.push(r.status);
    }
    assert!(codes[..10].iter().all(|s| *s == StatusCode::BAD_REQUEST));
    assert_eq!(codes[10], StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test]
async fn inactive_account_cannot_login(db: PgPool) {
    let app = TestApp::new(db);
    let id = app
        .make_user("mati@ujian.test", STRONG_PW, "PENGGUNA_LUARAN", false)
        .await;
    sqlx::query("UPDATE users SET status = 'TIDAK_AKTIF' WHERE id = $1")
        .bind(id)
        .execute(&app.db)
        .await
        .unwrap();

    let (mut c, r) = app.login_as("mati@ujian.test", STRONG_PW).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(c.get("/api/auth/me").await.status, StatusCode::UNAUTHORIZED);
}

// ---------------------------------------------------------------------
//  Tukar kata laluan + pembatalan sesi
// ---------------------------------------------------------------------
#[sqlx::test]
async fn forced_password_change_blocks_other_routes_until_changed(db: PgPool) {
    let app = TestApp::new(db);
    app.make_user("baru@ujian.test", "Sementara#123", "PENGGUNA_LUARAN", true)
        .await;

    let (mut c, r) = app.login_as("baru@ujian.test", "Sementara#123").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["must_change_password"], true);
    assert_eq!(r.json["redirect"], "/kemaskini-kata-laluan");

    // Laluan lain dialihkan; laluan dibenarkan masih boleh diakses
    let blocked = c.get("/api/auth/profile").await;
    assert_eq!(blocked.status, StatusCode::SEE_OTHER);
    assert_eq!(blocked.headers["location"], "/kemaskini-kata-laluan");
    assert_eq!(c.get("/api/auth/me").await.status, StatusCode::OK);

    // Validasi kata laluan baharu
    let bad = |pw: &str, old: &str| json!({ "kata_laluan_lama": old, "kata_laluan_baharu": pw });
    assert_eq!(
        c.post("/api/auth/change-password", bad("Pd1!", "Sementara#123"))
            .await
            .status,
        StatusCode::BAD_REQUEST
    ); // kurang 8 aksara
    assert_eq!(
        c.post(
            "/api/auth/change-password",
            bad("abcdefgh", "Sementara#123")
        )
        .await
        .status,
        StatusCode::BAD_REQUEST
    ); // terlalu lemah
    assert_eq!(
        c.post(
            "/api/auth/change-password",
            bad("Sementara#123", "Sementara#123")
        )
        .await
        .status,
        StatusCode::BAD_REQUEST
    ); // sama dengan lama
    assert_eq!(
        c.post("/api/auth/change-password", bad(STRONG_PW, "SALAH-lama1!"))
            .await
            .status,
        StatusCode::BAD_REQUEST
    ); // kata laluan lama salah

    let ok = c
        .post("/api/auth/change-password", bad(STRONG_PW, "Sementara#123"))
        .await;
    assert_eq!(ok.status, StatusCode::OK, "{}", ok.json);

    // Sekarang bebas
    assert_eq!(c.get("/api/auth/profile").await.status, StatusCode::OK);

    // Kata laluan lama tak lagi berfungsi; yang baharu berfungsi
    let mut c2 = app.client();
    assert_eq!(
        c2.login("baru@ujian.test", "Sementara#123").await.status,
        StatusCode::BAD_REQUEST
    );
    let r = c2.login("baru@ujian.test", STRONG_PW).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["must_change_password"], false);
}

#[sqlx::test]
async fn password_change_revokes_other_sessions(db: PgPool) {
    let app = TestApp::new(db);
    app.make_user("dua@ujian.test", STRONG_PW, "PENGGUNA_LUARAN", false)
        .await;

    let (mut a, _) = app.login_as("dua@ujian.test", STRONG_PW).await;
    let (mut b, _) = app.login_as("dua@ujian.test", STRONG_PW).await;
    assert_eq!(a.get("/api/auth/me").await.status, StatusCode::OK);
    assert_eq!(b.get("/api/auth/me").await.status, StatusCode::OK);

    let r = a
        .post(
            "/api/auth/change-password",
            json!({
                "kata_laluan_lama": STRONG_PW, "kata_laluan_baharu": "Baharu#Kukuh9876",
            }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);

    assert_eq!(
        a.get("/api/auth/me").await.status,
        StatusCode::OK,
        "sesi semasa kekal sah"
    );
    assert_eq!(
        b.get("/api/auth/me").await.status,
        StatusCode::UNAUTHORIZED,
        "sesi lain mesti dibatalkan"
    );
}

#[sqlx::test]
async fn logout_ends_session(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.logged_in("keluar@ujian.test", "PENGGUNA_LUARAN").await;
    assert_eq!(c.get("/api/auth/me").await.status, StatusCode::OK);
    assert_eq!(
        c.post("/api/auth/logout", json!({})).await.status,
        StatusCode::OK
    );
    assert_eq!(c.get("/api/auth/me").await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn session_id_changes_on_login(db: PgPool) {
    let app = TestApp::new(db);
    app.make_user("fix@ujian.test", STRONG_PW, "PENGGUNA_LUARAN", false)
        .await;
    let mut c = app.client();

    // Sesi pra-login (cth. dicipta oleh middleware pelawat) → cookie sedia ada
    let pre = c.get("/api/auth/captcha").await;
    let pre_cookie = pre
        .headers
        .get_all("set-cookie")
        .iter()
        .next()
        .map(|v| v.to_str().unwrap().to_string());

    let r = c.login("fix@ujian.test", STRONG_PW).await;
    assert_eq!(r.status, StatusCode::OK);
    let post_cookie = r
        .headers
        .get_all("set-cookie")
        .iter()
        .next()
        .map(|v| v.to_str().unwrap().to_string())
        .expect("cookie sesi mesti dikeluarkan semasa login");

    if let Some(pre) = pre_cookie {
        assert_ne!(
            pre.split(';').next(),
            post_cookie.split(';').next(),
            "ID sesi mesti berubah selepas login (elak session fixation)"
        );
    }
    assert!(post_cookie.contains("HttpOnly"));
    assert!(post_cookie.contains("SameSite=Lax"));
}

// ---------------------------------------------------------------------
//  Lupa kata laluan
// ---------------------------------------------------------------------
async fn forgot(c: &mut Client, emel: &str, no_kp: &str) -> Resp {
    let (token, answer) = c.captcha().await;
    c.post(
        "/api/auth/forgot-password",
        json!({
            "emel": emel, "no_kp": no_kp,
            "captcha_token": token, "captcha_answer": answer,
        }),
    )
    .await
}

#[sqlx::test]
async fn forgot_password_is_uniform_and_resets_only_on_match(db: PgPool) {
    let mut app = TestApp::new(db);
    let id = app
        .make_user("lupa@ujian.test", STRONG_PW, "PENGGUNA_LUARAN", false)
        .await;
    sqlx::query("UPDATE users SET no_kp = '900101145566' WHERE id = $1")
        .bind(id)
        .execute(&app.db)
        .await
        .unwrap();
    let mut c = app.client();

    // Emel tak wujud / No. KP tak padan → respons sama, tiada emel dihantar
    let unknown = forgot(&mut c, "tiada@ujian.test", "900101-14-5566").await;
    let mismatch = forgot(&mut c, "lupa@ujian.test", "800202-02-1234").await;
    assert_eq!(unknown.status, StatusCode::OK);
    assert_eq!(unknown.json, mismatch.json);
    assert!(app.take_mail().is_none());
    // Kata laluan lama masih berfungsi
    assert_eq!(
        c.login("lupa@ujian.test", STRONG_PW).await.status,
        StatusCode::OK
    );

    // Padan (No. KP dengan sengkang pun diterima) → emel + kata laluan baharu
    let ok = forgot(&mut c, "lupa@ujian.test", "900101-14-5566").await;
    assert_eq!(ok.json, unknown.json, "respons mesti sama walau berjaya");
    let mail = app.take_mail().expect("emel reset dihantar");
    assert_eq!(mail.recipient, "lupa@ujian.test");
    assert!(mail.sensitive, "emel kata laluan mesti ditanda sensitif");
    let temp = extract_password(&mail);

    let mut c2 = app.client();
    assert_eq!(
        c2.login("lupa@ujian.test", STRONG_PW).await.status,
        StatusCode::BAD_REQUEST
    );
    let r = c2.login("lupa@ujian.test", &temp).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["must_change_password"], true);
}

#[sqlx::test]
async fn forgot_password_revokes_existing_sessions_and_unlocks(db: PgPool) {
    let mut app = TestApp::new(db);
    let id = app
        .make_user("reset@ujian.test", STRONG_PW, "PENGGUNA_LUARAN", false)
        .await;
    sqlx::query("UPDATE users SET no_kp = '900101145566' WHERE id = $1")
        .bind(id)
        .execute(&app.db)
        .await
        .unwrap();

    let (mut victim, _) = app.login_as("reset@ujian.test", STRONG_PW).await;
    assert_eq!(victim.get("/api/auth/me").await.status, StatusCode::OK);
    sqlx::query("UPDATE users SET failed_attempts = 5, locked_until = NOW() + INTERVAL '10 minutes' WHERE id = $1")
        .bind(id).execute(&app.db).await.unwrap();

    let mut c = app.client();
    forgot(&mut c, "reset@ujian.test", "900101145566").await;
    let temp = extract_password(&app.take_mail().unwrap());

    assert_eq!(
        victim.get("/api/auth/me").await.status,
        StatusCode::UNAUTHORIZED,
        "sesi lama mesti dibatalkan selepas reset"
    );
    assert_eq!(
        c.login("reset@ujian.test", &temp).await.status,
        StatusCode::OK,
        "reset patut membuka kunci akaun"
    );
}

#[sqlx::test]
async fn forgot_password_requires_captcha_and_is_rate_limited(db: PgPool) {
    let app = TestApp::with_limits(db, Limits::production());
    let mut c = app.client();

    let r = c
        .post(
            "/api/auth/forgot-password",
            json!({
                "emel": "a@b.c", "no_kp": "900101145566",
                "captcha_token": "palsu", "captcha_answer": 1,
            }),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);

    // Had per-IP: 5 dalam 10 minit (satu sudah digunakan di atas)
    let mut last = StatusCode::OK;
    for _ in 0..5 {
        last = forgot(&mut c, "a@b.c", "900101145566").await.status;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test]
async fn forgot_password_per_email_limit_is_silent(db: PgPool) {
    // Per-IP longgar, per-emel ketat (3/jam): permintaan ke-4 tetap 200 tetapi tiada emel
    let mut limits = Limits::generous();
    limits.forgot_email = (3, 3600);
    let mut app = TestApp::with_limits(db, limits);
    let id = app
        .make_user("bom@ujian.test", STRONG_PW, "PENGGUNA_LUARAN", false)
        .await;
    sqlx::query("UPDATE users SET no_kp = '900101145566' WHERE id = $1")
        .bind(id)
        .execute(&app.db)
        .await
        .unwrap();

    let mut c = app.client();
    for _ in 0..4 {
        assert_eq!(
            forgot(&mut c, "bom@ujian.test", "900101145566")
                .await
                .status,
            StatusCode::OK
        );
    }
    let mut mails = 0;
    while app.take_mail().is_some() {
        mails += 1;
    }
    assert_eq!(
        mails, 3,
        "had per-emel mesti menghalang emel ke-4 (elak email bombing)"
    );
}
