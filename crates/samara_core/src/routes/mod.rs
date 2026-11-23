pub mod admin;
pub mod announcement;
pub mod audit;
pub mod auth;
pub mod lookup;
pub mod menu;
pub mod modules;
pub mod portal;
pub mod portal_card;
pub mod public;
pub mod realtime;
pub mod sys_menu;

use axum::Router;
use crate::{middleware::{enforce_pw_change, track_visitor}, state::AppState};

/// Route teras (tanpa middleware pelawat / paksa tukar kata laluan / `with_state`).
/// Digabung dengan modul app dalam [`crate::app::build_app`] supaya middleware
/// yang sama dilindungi ke atas route domain.
pub fn core_routes(state: &AppState) -> Router<AppState> {
    Router::new()
        .merge(public::router())
        .merge(auth::router(state.clone()))
        .merge(admin::router())
        .merge(announcement::router())
        .merge(audit::router())
        .merge(portal::router())
        .merge(portal_card::router())
        .merge(lookup::router())
        .merge(menu::router())
        .merge(modules::router())
        .merge(realtime::router())
        .merge(sys_menu::router())
}

/// Router teras lengkap (rujukan): route + middleware + state.
pub fn core_router(state: AppState) -> Router {
    core_routes(&state)
        .layer(axum::middleware::from_fn_with_state(state.clone(), track_visitor))
        .layer(axum::middleware::from_fn_with_state(state.clone(), enforce_pw_change))
        .with_state(state)
}

/// Alias kekal.
pub fn router(state: AppState) -> Router {
    core_router(state)
}
