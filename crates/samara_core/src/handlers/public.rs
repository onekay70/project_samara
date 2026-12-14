use axum::{extract::State, response::Html};

use crate::{app::html_page, state::AppState};

pub async fn portal(State(s): State<AppState>) -> Html<String> {
    html_page(include_str!("../../templates/portal.html"), &s.app_name)
}
pub async fn daftar(State(s): State<AppState>) -> Html<String> {
    html_page(include_str!("../../templates/daftar.html"), &s.app_name)
}
pub async fn login_page(State(s): State<AppState>) -> Html<String> {
    let sso = if s.oidc.is_some() {
        r#"<div class="auth-divider" style="margin:16px 0;text-align:center;color:var(--text-3);font-size:13px;">— atau —</div>
    <a class="btn btn-secondary" href="/auth/oidc/start" style="width:100%;text-align:center;" data-i18n="login.sso">Log masuk dengan SSO</a>"#
    } else {
        ""
    };
    let html = include_str!("../../templates/login.html").replace("{{OIDC_SSO}}", sso);
    html_page(&html, &s.app_name)
}
pub async fn lupa_kata_laluan(State(s): State<AppState>) -> Html<String> {
    html_page(
        include_str!("../../templates/lupa_kata_laluan.html"),
        &s.app_name,
    )
}
