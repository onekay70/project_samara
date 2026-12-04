//! Ujian integrasi kawalan akses (RBAC), pengesahan sesi secara langsung dan
//! tindakan pentadbir.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

// ---------------------------------------------------------------------
//  Matriks akses
// ---------------------------------------------------------------------
#[sqlx::test]
async fn api_access_matrix(db: PgPool) {
    let app = TestApp::new(db);
    let mut anon = app.client();
    let mut luaran = app.logged_in("luaran@ujian.test", "PENGGUNA_LUARAN").await;
    let mut pegawai = app.logged_in("pegawai@ujian.test", "PEGAWAI").await;
    let mut super_a = app.logged_in("super@ujian.test", "SUPER_ADMIN").await;

    // (laluan, anon, luaran, pegawai, super)
    let matrix = [
        ("/api/admin/pengguna", 401, 403, 403, 200),
        ("/api/admin/lookup/negeri", 401, 403, 403, 200),
        ("/api/admin/lookup/bandar", 401, 403, 403, 200),
        ("/api/lookup/negeri", 200, 200, 200, 200), // awam
        ("/api/auth/me", 401, 200, 200, 200),
        ("/api/auth/profile", 401, 200, 200, 200),
    ];
    for (path, a, l, p, s) in matrix {
        assert_eq!(anon.get(path).await.status.as_u16(), a, "anon    {path}");
        assert_eq!(luaran.get(path).await.status.as_u16(), l, "luaran  {path}");
        assert_eq!(pegawai.get(path).await.status.as_u16(), p, "pegawai {path}");
        assert_eq!(super_a.get(path).await.status.as_u16(), s, "super   {path}");
    }
}

#[sqlx::test]
async fn admin_lookup_mutations_require_super_admin(db: PgPool) {
    let app = TestApp::new(db);
    let mut anon = app.client();
    let mut pegawai = app.logged_in("pegawai@ujian.test", "PEGAWAI").await;
    let mut super_a = app.logged_in("super@ujian.test", "SUPER_ADMIN").await;
    let body = json!({ "kod": "UJI", "nama": "Negeri Ujian" });

    assert_eq!(
        anon.post("/api/admin/lookup/negeri", body.clone())
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        pegawai
            .post("/api/admin/lookup/negeri", body.clone())
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    let r = super_a.post("/api/admin/lookup/negeri", body.clone()).await;
    assert!(r.status.is_success(), "{}", r.json);

    // Duplikat → 409 (bukan 500)
    let dup = super_a.post("/api/admin/lookup/negeri", body).await;
    assert_eq!(dup.status, StatusCode::CONFLICT, "{}", dup.json);

    // Mutasi direkod dalam audit
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM audit_trails WHERE module = 'LOOKUP'")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert!(n >= 1, "audit untuk mutasi lookup tiada");
}

#[sqlx::test]
async fn html_pages_redirect_unauthorised_users(db: PgPool) {
    let app = TestApp::new(db);
    let mut anon = app.client();
    let mut luaran = app.logged_in("luaran@ujian.test", "PENGGUNA_LUARAN").await;

    for path in ["/admin/dashboard", "/admin/pengguna", "/admin/lookup"] {
        let a = anon.get(path).await;
        assert!(
            a.status.is_redirection()
                || a.status == StatusCode::UNAUTHORIZED
                || a.status == StatusCode::FORBIDDEN,
            "anon {path} → {}",
            a.status
        );
        let l = luaran.get(path).await;
        assert!(
            l.status != StatusCode::OK,
            "pengguna luaran tidak boleh lihat {path}"
        );
    }
}

// ---------------------------------------------------------------------
//  Sesi disahkan terhadap DB setiap permintaan
// ---------------------------------------------------------------------
#[sqlx::test]
async fn deactivated_user_session_is_rejected_immediately(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    let id = app
        .make_user("nyahaktif@ujian.test", STRONG_PW, "PENGGUNA_LUARAN", false)
        .await;
    assert_eq!(
        c.login("nyahaktif@ujian.test", STRONG_PW).await.status,
        StatusCode::OK
    );
    assert_eq!(c.get("/api/auth/me").await.status, StatusCode::OK);

    sqlx::query("UPDATE users SET status = 'TIDAK_AKTIF' WHERE id = $1")
        .bind(id)
        .execute(&app.db)
        .await
        .unwrap();
    assert_eq!(c.get("/api/auth/me").await.status, StatusCode::UNAUTHORIZED);

    // Walaupun diaktifkan semula, sesi lama sudah dibuang
    sqlx::query("UPDATE users SET status = 'AKTIF' WHERE id = $1")
        .bind(id)
        .execute(&app.db)
        .await
        .unwrap();
    assert_eq!(c.get("/api/auth/me").await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn deleted_user_session_is_rejected(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    let id = app
        .make_user("padam@ujian.test", STRONG_PW, "PENGGUNA_LUARAN", false)
        .await;
    assert_eq!(
        c.login("padam@ujian.test", STRONG_PW).await.status,
        StatusCode::OK
    );

    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(id)
        .execute(&app.db)
        .await
        .unwrap();
    assert_eq!(c.get("/api/auth/me").await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn role_changes_apply_without_relogin(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    let id = app
        .make_user("naik@ujian.test", STRONG_PW, "PENGGUNA_LUARAN", false)
        .await;
    assert_eq!(
        c.login("naik@ujian.test", STRONG_PW).await.status,
        StatusCode::OK
    );
    assert_eq!(
        c.get("/api/admin/pengguna").await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(c.get("/api/auth/me").await.json["role"], "PENGGUNA_LUARAN");

    // Perubahan peranan terus kelihatan, tetapi PEGAWAI tiada akses pentadbiran.
    sqlx::query("INSERT INTO user_roles (user_id, role_kod) VALUES ($1, 'PEGAWAI')")
        .bind(id)
        .execute(&app.db)
        .await
        .unwrap();
    assert_eq!(c.get("/api/auth/me").await.json["role"], "PEGAWAI");
    assert_eq!(
        c.get("/api/admin/pengguna").await.status,
        StatusCode::FORBIDDEN
    );

    // Turun taraf serta-merta
    sqlx::query("DELETE FROM user_roles WHERE user_id = $1 AND role_kod = 'PEGAWAI'")
        .bind(id)
        .execute(&app.db)
        .await
        .unwrap();
    assert_eq!(c.get("/api/auth/me").await.json["role"], "PENGGUNA_LUARAN");
    assert_eq!(
        c.get("/api/admin/pengguna").await.status,
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test]
async fn bumping_session_version_invalidates_sessions(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    let id = app
        .make_user("versi@ujian.test", STRONG_PW, "PENGGUNA_LUARAN", false)
        .await;
    c.login("versi@ujian.test", STRONG_PW).await;
    assert_eq!(c.get("/api/auth/me").await.status, StatusCode::OK);

    sqlx::query("UPDATE users SET session_version = session_version + 1 WHERE id = $1")
        .bind(id)
        .execute(&app.db)
        .await
        .unwrap();
    assert_eq!(c.get("/api/auth/me").await.status, StatusCode::UNAUTHORIZED);
}

// ---------------------------------------------------------------------
//  Tindakan pentadbir
// ---------------------------------------------------------------------
#[sqlx::test]
async fn pii_is_masked_for_non_super_admin(db: PgPool) {
    let app = TestApp::new(db);
    let target = app
        .make_user("sasaran@ujian.test", STRONG_PW, "PENGGUNA_LUARAN", false)
        .await;
    sqlx::query("UPDATE users SET no_kp = '900101145566' WHERE id = $1")
        .bind(target)
        .execute(&app.db)
        .await
        .unwrap();

    sqlx::query(
        r#"INSERT INTO roles (kod, label, keterangan, tahap, is_system, is_default, kebenaran)
           VALUES ('AUDITOR', 'Auditor', 'Pentadbir tanpa akses penuh', 40, FALSE, FALSE,
                   ARRAY['admin.akses', 'pengguna.urus'])"#,
    )
    .execute(&app.db)
    .await
    .unwrap();
    app.make_user("auditor@ujian.test", STRONG_PW, "AUDITOR", false)
        .await;
    let mut auditor = app.client();
    assert_eq!(
        auditor.login("auditor@ujian.test", STRONG_PW).await.status,
        StatusCode::OK
    );
    let mut super_a = app.logged_in("super@ujian.test", "SUPER_ADMIN").await;

    let find = |v: &serde_json::Value| -> String {
        v["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|u| u["emel"] == "sasaran@ujian.test")
            .unwrap()["no_kp"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let p = auditor.get("/api/admin/pengguna?q=sasaran").await;
    let s = super_a.get("/api/admin/pengguna?q=sasaran").await;
    assert_eq!(find(&p.json), "******-**-5566");
    assert_eq!(find(&s.json), "900101145566");
    assert!(
        !p.text.contains("900101145566"),
        "No. KP penuh bocor kepada pegawai"
    );
}

#[sqlx::test]
async fn super_admin_creates_user_who_must_change_password(db: PgPool) {
    let app = TestApp::new(db);
    let mut admin = app.logged_in("super@ujian.test", "SUPER_ADMIN").await;

    let r = admin
        .post(
            "/api/admin/pengguna",
            json!({
                "nama_penuh": "Pegawai Baharu", "emel": "Baru@Ujian.Test",
                "kata_laluan": "Sementara#2026", "roles": ["PEGAWAI"],
            }),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);

    let mut c = app.client();
    let l = c.login("baru@ujian.test", "Sementara#2026").await;
    assert_eq!(l.status, StatusCode::OK, "{}", l.json);
    assert_eq!(l.json["must_change_password"], true);

    // Peranan tidak sah ditolak
    let bad = admin
        .post(
            "/api/admin/pengguna",
            json!({
                "nama_penuh": "Penyamar", "emel": "x@ujian.test",
                "kata_laluan": "Sementara#2026", "roles": ["DEWA"],
            }),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);

    // Hanya Super Admin boleh cipta
    let mut pegawai = app.logged_in("p@ujian.test", "PEGAWAI").await;
    let forbidden = pegawai
        .post(
            "/api/admin/pengguna",
            json!({
                "nama_penuh": "Lain Lain", "emel": "y@ujian.test",
                "kata_laluan": "Sementara#2026", "roles": ["PEGAWAI"],
            }),
        )
        .await;
    assert_eq!(forbidden.status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn admin_cannot_deactivate_self(db: PgPool) {
    let app = TestApp::new(db);
    let id = app
        .make_user("super@ujian.test", STRONG_PW, "SUPER_ADMIN", false)
        .await;
    let (mut admin, _) = app.login_as("super@ujian.test", STRONG_PW).await;

    let r = admin
        .patch(
            &format!("/api/admin/pengguna/{id}"),
            json!({
                "nama_penuh": "Pentadbir", "roles": ["SUPER_ADMIN"], "status": "TIDAK_AKTIF",
            }),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.json);

    let (status,): (String,) = sqlx::query_as("SELECT status FROM users WHERE id = $1")
        .bind(id)
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(status, "AKTIF");
}

#[sqlx::test]
async fn admin_password_reset_revokes_victim_sessions_and_clears_lockout(db: PgPool) {
    let app = TestApp::new(db);
    let victim_id = app
        .make_user("mangsa@ujian.test", STRONG_PW, "PENGGUNA_LUARAN", false)
        .await;
    let mut admin = app.logged_in("super@ujian.test", "SUPER_ADMIN").await;
    let (mut victim, _) = app.login_as("mangsa@ujian.test", STRONG_PW).await;
    assert_eq!(victim.get("/api/auth/me").await.status, StatusCode::OK);

    sqlx::query("UPDATE users SET failed_attempts = 5, locked_until = NOW() + INTERVAL '10 minutes' WHERE id = $1")
        .bind(victim_id).execute(&app.db).await.unwrap();

    let r = admin
        .patch(
            &format!("/api/admin/pengguna/{victim_id}"),
            json!({
                "nama_penuh": "Mangsa Ujian", "roles": ["PENGGUNA_LUARAN"],
                "status": "AKTIF", "kata_laluan": "Admin#Reset2026",
            }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);

    assert_eq!(
        victim.get("/api/auth/me").await.status,
        StatusCode::UNAUTHORIZED
    );
    let mut c = app.client();
    let l = c.login("mangsa@ujian.test", "Admin#Reset2026").await;
    assert_eq!(l.status, StatusCode::OK, "{}", l.json);
    assert_eq!(l.json["must_change_password"], true);
}

#[sqlx::test]
async fn unknown_user_id_returns_404_not_500(db: PgPool) {
    let app = TestApp::new(db);
    let mut admin = app.logged_in("super@ujian.test", "SUPER_ADMIN").await;
    let r = admin
        .get(&format!("/api/admin/pengguna/{}", Uuid::new_v4()))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

// ---------------------------------------------------------------------
//  Header keselamatan
// ---------------------------------------------------------------------
#[sqlx::test]
async fn security_headers_present(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    let r = c.get("/api/lookup/negeri").await;

    let h = |n: &str| {
        r.headers
            .get(n)
            .map(|v| v.to_str().unwrap().to_string())
            .unwrap_or_default()
    };
    assert_eq!(h("x-frame-options"), "DENY");
    assert_eq!(h("x-content-type-options"), "nosniff");
    assert!(h("content-security-policy").contains("frame-ancestors 'none'"));
    assert!(h("content-security-policy").contains("object-src 'none'"));
    assert!(
        h("content-security-policy").contains("nonce-"),
        "CSP Fasa C mesti ada nonce"
    );
    assert!(
        !h("content-security-policy").contains("script-src 'self' 'unsafe-inline'"),
        "script-src tidak lagi unsafe-inline"
    );
    assert_eq!(
        h("strict-transport-security"),
        "max-age=0",
        "HSTS dimatikan dalam mod HTTP dev"
    );
    assert!(h("permissions-policy").contains("camera=()"));
}

#[sqlx::test]
async fn seeded_super_admin_has_no_default_password(db: PgPool) {
    // Tanpa password → dijana rawak, wajib ditukar; kata laluan lama yang biasa tidak berfungsi.
    samara_core::app::seed_super_admin(&db, "admin@ujian.test", None)
        .await
        .unwrap();
    let app = TestApp::new(db);
    let (flag, n): (bool, i64) = sqlx::query_as(
        "SELECT require_password_change, (SELECT COUNT(*) FROM user_roles WHERE role_kod = 'SUPER_ADMIN')
         FROM users WHERE emel = 'admin@ujian.test'").fetch_one(&app.db).await.unwrap();
    assert!(flag);
    assert_eq!(n, 1);

    for guess in ["Admin@123", "admin", "password", "Samara@123"] {
        let (_, r) = app.login_as("admin@ujian.test", guess).await;
        assert_eq!(
            r.status,
            StatusCode::BAD_REQUEST,
            "kata laluan lalai '{guess}' tidak sepatutnya berfungsi"
        );
    }

    // Idempoten: panggilan kedua tidak mencipta admin lain
    samara_core::app::seed_super_admin(&app.db, "lain@ujian.test", None)
        .await
        .unwrap();
    let (cnt,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM user_roles WHERE role_kod = 'SUPER_ADMIN'")
            .fetch_one(&app.db)
            .await
            .unwrap();
    assert_eq!(cnt, 1);
}
