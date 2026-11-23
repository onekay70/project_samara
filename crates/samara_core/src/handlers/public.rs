use axum::{extract::State, response::Html};

use crate::{app::html_page, state::AppState};

pub async fn portal(State(s): State<AppState>) -> Html<String> {
    html_page(include_str!("../../templates/portal.html"), &s.app_name)
}
pub async fn daftar(State(s): State<AppState>) -> Html<String> {
    html_page(include_str!("../../templates/daftar.html"), &s.app_name)
}
pub async fn login_page(State(s): State<AppState>) -> Html<String> {
    html_page(include_str!("../../templates/login.html"), &s.app_name)
}
pub async fn lupa_kata_laluan(State(s): State<AppState>) -> Html<String> {
    html_page(include_str!("../../templates/lupa_kata_laluan.html"), &s.app_name)
}
