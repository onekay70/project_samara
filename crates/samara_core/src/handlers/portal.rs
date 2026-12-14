use axum::{extract::State, response::Html, Json};

use crate::{
    app::html_page, error::AppError, middleware::PageUser, models::VisitorStats, services::visitor,
    state::AppState,
};

pub async fn dashboard_page(State(s): State<AppState>, PageUser(_): PageUser) -> Html<String> {
    html_page(
        include_str!("../../templates/portal_dashboard.html"),
        &s.app_name,
    )
}

pub async fn kemaskini_kata_laluan_page(
    State(s): State<AppState>,
    PageUser(_): PageUser,
) -> Html<String> {
    html_page(
        include_str!("../../templates/kemaskini_kata_laluan.html"),
        &s.app_name,
    )
}

/// GET /api/public/stats — kaunter pelawat (tanpa auth)
pub async fn public_stats(State(state): State<AppState>) -> Result<Json<VisitorStats>, AppError> {
    visitor::stats(&state.db)
        .await
        .map(Json)
        .map_err(AppError::from)
}
