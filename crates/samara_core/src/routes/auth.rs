use crate::{
    handlers,
    middleware::{
        captcha_rate_limit, change_pw_rate_limit, daftar_rate_limit, forgot_rate_limit,
        login_rate_limit,
    },
    state::AppState,
};
use axum::{
    extract::DefaultBodyLimit,
    middleware,
    routing::{get, post},
    Router,
};

pub fn router(state: AppState) -> Router<AppState> {
    // ==== Register (rate-limit ketat) ====
    let register = Router::new()
        .route("/api/auth/register", post(handlers::auth::register))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            daftar_rate_limit,
        ));

    // ==== Login (rate-limit sederhana) ====
    let login = Router::new()
        .route("/api/auth/login", post(handlers::auth::login))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            login_rate_limit,
        ));

    // ==== Forgot password (rate-limit per-IP; per-emel dalam handler) ====
    let forgot = Router::new()
        .route(
            "/api/auth/forgot-password",
            post(handlers::auth::forgot_password),
        )
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            forgot_rate_limit,
        ));

    // ==== Tukar kata laluan (elak brute-force kata laluan semasa) ====
    let change_pw = Router::new()
        .route(
            "/api/auth/change-password",
            post(handlers::auth::change_password),
        )
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            change_pw_rate_limit,
        ));

    let captcha = Router::new()
        .route("/api/auth/captcha", get(handlers::auth::get_captcha))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            captcha_rate_limit,
        ));

    // ==== Lain-lain ====
    let misc = Router::new()
        .route("/api/auth/logout", post(handlers::auth::logout))
        .route("/api/auth/me", get(handlers::auth::me))
        .route(
            "/api/auth/profile",
            get(handlers::auth::get_profile).patch(handlers::auth::update_profile),
        );

    // ==== OIDC SSO (404 jika dinyahaktif) ====
    let oidc = Router::new()
        .route("/auth/oidc/start", get(handlers::oidc::start))
        .route("/auth/oidc/callback", get(handlers::oidc::callback))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            login_rate_limit,
        ));

    register
        .merge(login)
        .merge(forgot)
        .merge(change_pw)
        .merge(captcha)
        .merge(misc)
        .merge(oidc)
        // Had body ketat untuk semua route auth: JSON sahaja, tanpa upload.
        // Layer ini lebih dalam daripada had global dalam build_app, jadi
        // extension DefaultBodyLimitKind di sini yang extractor Json guna.
        // Upload registry tidak lalu route ini dan kekal pada had 6 MiB global.
        .layer(DefaultBodyLimit::max(crate::app::AUTH_MAX_BODY_BYTES))
}
