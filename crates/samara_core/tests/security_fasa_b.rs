//! Fasa B — polisi kata laluan, MFA TOTP, tetapan emel, CSP helper.
//! Emel ujian menggunakan mailer saluran ujian (tiada SMTP sebenar).

mod common;

use axum::http::StatusCode;
use common::*;
use samara_core::services::totp;
use serde_json::json;

#[sqlx::test]
async fn mail_settings_super_admin_only(db: sqlx::PgPool) {
    let mut app = TestApp::new(db);
    let mut pegawai = app.logged_in("mail-peg2@ujian.test", "PEGAWAI").await;
    assert_eq!(
        pegawai.get("/api/admin/mail/settings").await.status,
        StatusCode::FORBIDDEN
    );

    let mut sa = app.logged_in("mail-sa@ujian.test", "SUPER_ADMIN").await;
    let st = sa.get("/api/admin/mail/settings").await;
    assert_eq!(st.status, StatusCode::OK, "{}", st.json);
    assert!(st.json.get("configured").is_some());
    assert!(st.json.get("dev_mode").is_some());

    let test = sa
        .post(
            "/api/admin/mail/test",
            json!({ "recipient": "ujian-fasa-b@ujian.test" }),
        )
        .await;
    assert_eq!(test.status, StatusCode::OK, "{}", test.json);
    // Pastikan emel masuk saluran ujian (bukan SMTP luaran)
    let mail = app.take_mail().expect("emel ujian diqueue");
    assert!(mail.recipient.contains("ujian-fasa-b@ujian.test"));
    assert!(!mail.sensitive);
}

#[sqlx::test]
async fn totp_mfa_enroll_and_login(db: sqlx::PgPool) {
    let app = TestApp::new(db);
    let mut sa = app.logged_in("mfa-sa@ujian.test", "SUPER_ADMIN").await;

    let st0 = sa.get("/api/auth/mfa/totp/status").await;
    assert_eq!(st0.status, StatusCode::OK);
    assert_eq!(st0.json["totp_enabled"], false);

    let setup = sa.post("/api/auth/mfa/totp/setup", json!({})).await;
    assert_eq!(setup.status, StatusCode::OK, "{}", setup.json);
    let secret = setup.json["secret"].as_str().expect("secret").to_string();
    assert!(setup.json["otpauth_url"]
        .as_str()
        .unwrap_or("")
        .starts_with("otpauth://"));

    let code = totp::generate_code_now(&secret).expect("kod TOTP");
    let confirm = sa
        .post("/api/auth/mfa/totp/confirm", json!({ "code": code }))
        .await;
    assert_eq!(confirm.status, StatusCode::OK, "{}", confirm.json);
    assert_eq!(confirm.json["totp_enabled"], true);

    // Login tanpa kod → gagal
    let mut c = app.client();
    let bad = c.login("mfa-sa@ujian.test", STRONG_PW).await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{}", bad.json);

    // Login dengan kod → OK
    let code2 = totp::generate_code_now(&secret).expect("kod TOTP 2");
    let (token, answer) = c.captcha().await;
    let ok = c
        .post(
            "/api/auth/login",
            json!({
                "emel": "mfa-sa@ujian.test",
                "kata_laluan": STRONG_PW,
                "totp_code": code2,
                "captcha_token": token,
                "captcha_answer": answer,
            }),
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK, "{}", ok.json);
}

#[test]
fn csp_nonce_helper_shapes() {
    let n = samara_core::app::generate_csp_nonce();
    assert_eq!(n.len(), 32);
    assert!(n.chars().all(|c| c.is_ascii_hexdigit()));
    let dir = samara_core::app::script_src_with_nonce(&n);
    assert!(dir.contains(&format!("'nonce-{n}'")));
    let http = samara_core::app::csp_header_value(false);
    let https = samara_core::app::csp_header_value(true);
    let http_s = http.to_str().unwrap();
    let https_s = https.to_str().unwrap();
    assert!(!http_s.contains("upgrade-insecure-requests"));
    assert!(https_s.contains("upgrade-insecure-requests"));
}
