//! Fasa O: OIDC dinyahaktif → 404; login tanpa butang SSO.
mod common;

use axum::http::StatusCode;
use common::*;
use sqlx::PgPool;

#[sqlx::test]
async fn oidc_start_404_when_disabled(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    let r = c.get("/auth/oidc/start").await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn oidc_callback_redirects_login_when_disabled(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    let r = c.get("/auth/oidc/callback?code=x&state=y").await;
    assert!(
        r.status.is_redirection(),
        "status={}",
        r.status
    );
    let loc = r
        .headers
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(
        loc.contains("/login"),
        "callback dinyahaktif mesti ke login, dapat: {loc}"
    );
}

#[sqlx::test]
async fn login_page_hides_sso_when_oidc_off(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    let r = c.get("/login").await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(!r.text.contains("/auth/oidc/start"));
    assert!(!r.text.contains("{{OIDC_SSO}}"));
}
