pub mod admin;
pub mod announcement;
pub mod audit;
pub mod auth;
pub mod cms_page;
pub mod incidents;
pub mod jabatan;
pub mod letterhead;
pub mod lookup;
pub mod mail_settings;
pub mod menu;
pub mod mfa;
pub mod module_wizard;
pub mod modules;
pub mod notifications;
pub mod portal;
pub mod portal_card;
pub mod portal_settings;
pub mod public;
pub mod realtime;
pub mod registry_crud;
pub mod seo;
pub mod sys_menu;

use crate::{
    middleware::{enforce_pw_change, track_visitor},
    state::AppState,
};
use axum::Router;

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
        .merge(portal_settings::router())
        .merge(cms_page::router())
        .merge(seo::router())
        .merge(lookup::router())
        .merge(letterhead::router())
        .merge(menu::router())
        .merge(modules::router())
        .merge(module_wizard::router())
        .merge(realtime::router())
        .merge(notifications::router())
        .merge(registry_crud::router())
        .merge(mail_settings::router())
        .merge(mfa::router())
        .merge(incidents::router())
        .merge(jabatan::router())
        .merge(sys_menu::router())
}

/// Router teras lengkap (rujukan): route + middleware + state.
pub fn core_router(state: AppState) -> Router {
    core_routes(&state)
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            track_visitor,
        ))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            enforce_pw_change,
        ))
        .with_state(state)
}

/// Alias kekal.
pub fn router(state: AppState) -> Router {
    core_router(state)
}
