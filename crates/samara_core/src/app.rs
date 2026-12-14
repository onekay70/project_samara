//! Pembinaan aplikasi (router + lapisan keselamatan) — dikongsi oleh binary
//! produk dan ujian integrasi supaya ujian menguji susunan lapisan sebenar.

use axum::{
    extract::DefaultBodyLimit,
    http::{header, HeaderValue, Method},
    response::Html,
    Router,
};
use tower_http::{
    cors::CorsLayer, services::ServeDir, set_header::SetResponseHeaderLayer, trace::TraceLayer,
};
use tower_sessions::{cookie::SameSite, Expiry, SessionManagerLayer};

use crate::{
    handlers::auth::hash_password_async,
    middleware::origin_check::{origin_check, OriginPolicy},
    routes,
    services::{generate_password, session_store::PgSessionStore},
    state::AppState,
};

/// Content-Security-Policy asas (tanpa nonce) — ujian / rujukan sahaja.
/// Produksi runtime guna [`csp_policy_with_nonce`] melalui middleware.
pub const CSP: &str = "default-src 'self'; \
    script-src 'self'; \
    style-src 'self'; \
    style-src-elem 'self'; \
    style-src-attr 'unsafe-inline'; \
    img-src 'self' data:; \
    font-src 'self' data:; \
    connect-src 'self'; \
    object-src 'none'; \
    base-uri 'self'; \
    form-action 'self'; \
    frame-ancestors 'none'";

/// Jana nonce CSP (hex, 16 bait).
pub fn generate_csp_nonce() -> String {
    use rand::RngCore;
    let mut buf = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut buf);
    hex::encode(buf)
}

/// Arahan `script-src` dengan nonce (tiada `'unsafe-inline'`).
pub fn script_src_with_nonce(nonce: &str) -> String {
    format!("script-src 'self' 'nonce-{nonce}'")
}

/// Dasar CSP penuh dengan nonce (Fasa C langkah 2).
pub fn csp_policy_with_nonce(secure: bool, nonce: &str) -> String {
    // style-src-elem + nonce untuk <style>; style-src-attr kekalkan inline attributes.
    let mut p = format!(
        "default-src 'self'; \
         script-src 'self' 'nonce-{nonce}'; \
         style-src 'self'; \
         style-src-elem 'self' 'nonce-{nonce}'; \
         style-src-attr 'unsafe-inline'; \
         img-src 'self' data:; \
         font-src 'self' data:; \
         connect-src 'self'; \
         object-src 'none'; \
         base-uri 'self'; \
         form-action 'self'; \
         frame-ancestors 'none'"
    );
    if secure {
        p.push_str("; upgrade-insecure-requests");
    }
    p
}

/// Header CSP statik (fallback / ujian tanpa middleware nonce).
pub fn csp_header_value(secure: bool) -> HeaderValue {
    let policy = csp_policy_with_nonce(secure, "static-fallback-not-for-inline");
    HeaderValue::from_str(&policy).unwrap_or_else(|_| HeaderValue::from_static(CSP))
}

/// Had badan request global (JSON + muat naik lampiran registry ≤5 MiB).
/// Route auth yang tidak perlukan saiz ini guna had lebih ketat:
/// [`AUTH_MAX_BODY_BYTES`].
pub const MAX_BODY_BYTES: usize = 6 * 1024 * 1024;

/// Had badan request untuk route auth (`/api/auth/*`): JSON kecil sahaja.
/// 64 KB lebih daripada cukup untuk login/daftar/profil dan elak body
/// besar sampai ke handler auth. Upload registry kekal pada had global.
pub const AUTH_MAX_BODY_BYTES: usize = 64 * 1024;

/// Nama aplikasi lalai (boleh ditukar melalui env `APP_NAME`).
pub const DEFAULT_APP_NAME: &str = "PROJECT SAMARA";
/// Nama cookie sesi lalai (boleh ditukar melalui env `SESSION_COOKIE`).
pub const DEFAULT_SESSION_COOKIE: &str = "samara.sid";

/// Folder `static/` enjin — override: `SAMARA_CORE_STATIC` (Docker).
fn core_static_dir() -> std::path::PathBuf {
    std::env::var_os("SAMARA_CORE_STATIC")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/static")))
}

/// Konfigurasi peringkat HTTP.
#[derive(Debug, Clone)]
pub struct AppConfig {
    /// HTTPS: cookie `Secure` + HSTS.
    pub secure: bool,
    /// Asal yang dibenarkan untuk CORS.
    pub allowed_origin: String,
    /// Nama produk (paparan UI / emel).
    pub app_name: String,
    /// Nama cookie sesi.
    pub session_cookie: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            secure: false,
            allowed_origin: "http://127.0.0.1:3500".into(),
            app_name: DEFAULT_APP_NAME.into(),
            session_cookie: DEFAULT_SESSION_COOKIE.into(),
        }
    }
}

/// Baca env boolean (`true`/`1`/`yes`).
pub fn env_flag(name: &str) -> bool {
    std::env::var(name)
        .map(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
        .unwrap_or(false)
}

/// Senarai kod peranan dipisah koma (kosong dibuang).
pub fn parse_role_list(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Adakah sebarang `roles` pengguna sepadan senarai enforce?
pub fn role_list_hit(user_roles: &[String], enforce: &[String]) -> bool {
    if enforce.is_empty() {
        return false;
    }
    user_roles.iter().any(|r| {
        enforce
            .iter()
            .any(|e| e.eq_ignore_ascii_case(r) || (*e == "*" && r == "SUPER_ADMIN"))
    })
}

/// `MFA_ENFORCE_ROLES` — jika env tidak ditetapkan:
/// - `SESSION_SECURE=true` → lalai `SUPER_ADMIN`
/// - selain itu → kosong (dev mesra)
pub fn mfa_enforce_roles_from_env(secure: bool) -> Vec<String> {
    match std::env::var("MFA_ENFORCE_ROLES") {
        Ok(v) => parse_role_list(&v),
        Err(_) if secure => vec!["SUPER_ADMIN".into()],
        Err(_) => Vec::new(),
    }
}

/// Chrome header admin: tema + BM/EN + loceng notifikasi + menu pengguna.
const ADMIN_TOPCHROME: &str = include_str!("../templates/partials/admin_topchrome.html");
/// Skrip asas admin (theme / i18n / notifications / sidebar).
const ADMIN_SCRIPTS: &str = include_str!("../templates/partials/admin_scripts.html");
/// Sprite ikon Tabler (lokal) — `<use href="#ti-…">`.
const ICON_SPRITE: &str = include_str!("../templates/partials/icon_sprite.svg");

/// Query bust untuk CSS/JS kritikal (elak browser cache lama rosakkan tema/UI).
const ASSET_V: &str = "20261204h";

/// Ganti `{{APP_NAME}}` (+ chrome admin jika templat ada penanda) dalam HTML statik.
/// Sprite ikon: `{{ICON_SPRITE}}` atau auto-suntik sekali selepas `<body…>` jika tiada penanda.
pub fn html_page(template: &str, app_name: &str) -> Html<String> {
    let mut html = template
        .replace("{{APP_NAME}}", app_name)
        .replace("{{ADMIN_TOPCHROME}}", ADMIN_TOPCHROME)
        .replace("{{ADMIN_SCRIPTS}}", ADMIN_SCRIPTS)
        .replace("{{ICON_SPRITE}}", ICON_SPRITE);

    // Elak sprite berganda (ADMIN_TOPCHROME sudah bawa {{ICON_SPRITE}}).
    if !html.contains("id=\"ti-bell\"") {
        if let Some(idx) = html.find("<body") {
            if let Some(end) = html[idx..].find('>') {
                let insert_at = idx + end + 1;
                html.insert_str(insert_at, &format!("\n{ICON_SPRITE}\n"));
            }
        }
    }

    // Cache-bust aset chrome (tema / soft UI) tanpa ubah setiap templat.
    for path in [
        "/static/css/theme.css",
        "/static/css/style.css",
        "/static/css/icons.css",
        "/static/js/theme.js",
        "/static/js/user-menu.js",
        "/static/js/icons.js",
        "/static/js/sidebar.js",
        "/static/js/i18n.js",
        "/static/js/notifications.js",
        "/static/js/roles.js",
    ] {
        let from = format!("\"{path}\"");
        let to = format!("\"{path}?v={ASSET_V}\"");
        html = html.replace(&from, &to);
    }

    Html(html)
}

/// Bina `Router` lengkap: teras enjin + `extra` (modul app), middleware auth
/// bersama, kemudian sesi/CORS/CSP.
///
/// `extra` ialah `Router<AppState>` (belum `with_state`) supaya ia menerima
/// middleware `enforce_pw_change` / `track_visitor` yang sama dengan route teras.
pub fn build_app(
    state: AppState,
    cfg: &AppConfig,
    extra: Router<AppState>,
) -> anyhow::Result<Router> {
    use crate::middleware::{enforce_pw_change, track_visitor};
    use anyhow::Context;

    // ---- Sesi (cookie) ----
    let session_layer = SessionManagerLayer::new(PgSessionStore::new(state.db.clone()))
        .with_secure(cfg.secure)
        .with_http_only(true)
        .with_same_site(SameSite::Lax)
        .with_expiry(Expiry::OnInactivity(
            tower_sessions::cookie::time::Duration::hours(8),
        ))
        .with_name(cfg.session_cookie.clone());

    // ---- CORS ----
    let cors = CorsLayer::new()
        .allow_origin(
            cfg.allowed_origin
                .parse::<HeaderValue>()
                .context("ALLOWED_ORIGIN tidak sah")?,
        )
        .allow_methods([Method::GET, Method::POST, Method::DELETE, Method::PATCH])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION, header::COOKIE])
        .allow_credentials(true);

    // ---- Header keselamatan (CSP dinamik + nonce dalam middleware berasingan) ----
    let security = tower::ServiceBuilder::new()
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            HeaderValue::from_static("strict-origin-when-cross-origin"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::HeaderName::from_static("permissions-policy"),
            HeaderValue::from_static("geolocation=(), microphone=(), camera=()"),
        ));

    let csp_cfg = crate::middleware::CspLayerConfig { secure: cfg.secure };

    // HSTS hanya bermakna (dan selamat) di atas HTTPS
    let hsts = SetResponseHeaderLayer::if_not_present(
        header::STRICT_TRANSPORT_SECURITY,
        if cfg.secure {
            HeaderValue::from_static("max-age=31536000; includeSubDomains")
        } else {
            HeaderValue::from_static("max-age=0")
        },
    );

    let origin_policy = OriginPolicy::new([cfg.allowed_origin.as_str()]);

    // Penahanan audit/mail automatik (polisi DB; lalai nyahaktif).
    crate::services::retention::spawn_loop(state.db.clone());

    Ok(routes::core_routes(&state)
        .merge(extra)
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            track_visitor,
        ))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            enforce_pw_change,
        ))
        .with_state(state)
        .nest_service("/static", ServeDir::new(core_static_dir()))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(axum::middleware::from_fn_with_state(
            origin_policy,
            origin_check,
        ))
        .layer(session_layer)
        .layer(cors)
        .layer(axum::middleware::from_fn_with_state(
            csp_cfg,
            crate::middleware::csp_nonce_middleware,
        ))
        .layer(security)
        .layer(hsts)
        .layer(TraceLayer::new_for_http()))
}

/// Cipta Super Admin pertama jika belum ada (tiada pengguna dengan kebenaran `*`).
///
/// Tiada kata laluan lalai: jika `password` tiada → jana rawak (dilog sekali).
/// Akaun wajib tukar kata laluan semasa log masuk pertama.
pub async fn seed_super_admin(
    db: &sqlx::PgPool,
    emel: &str,
    password: Option<String>,
) -> anyhow::Result<()> {
    let (bil,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM user_roles ur JOIN roles r ON r.kod = ur.role_kod
                        WHERE '*' = ANY(r.kebenaran)",
    )
    .fetch_one(db)
    .await?;

    if bil == 0 {
        let (pw, generated) = match password {
            Some(p) if !p.trim().is_empty() => (p, false),
            _ => (generate_password(), true),
        };
        let hash = hash_password_async(pw.clone()).await?;

        let (user_id,): (uuid::Uuid,) = sqlx::query_as(
            r#"INSERT INTO users (nama_penuh, emel, jabatan, kata_laluan_hash, status,
                                  require_password_change)
               VALUES ('Pentadbir Sistem', $1, 'Unit Teknologi Maklumat', $2,
                       'AKTIF', TRUE)
               RETURNING id"#,
        )
        .bind(emel)
        .bind(&hash)
        .fetch_one(db)
        .await?;

        sqlx::query(
            "INSERT INTO user_roles (user_id, role_kod)
             VALUES ($1, 'SUPER_ADMIN')
             ON CONFLICT DO NOTHING",
        )
        .bind(user_id)
        .execute(db)
        .await?;

        if generated {
            // Dipaparkan SEKALI sahaja pada konsol; pengguna wajib tukar semasa login pertama.
            tracing::warn!(
                "⚠️  Super Admin dicipta → {} | kata laluan sementara: {}  \
                            (dipaparkan sekali sahaja; wajib ditukar semasa log masuk pertama)",
                emel,
                pw
            );
        } else {
            tracing::warn!(
                "⚠️  Super Admin dicipta → {} (kata laluan daripada ADMIN_PASSWORD; \
                            wajib ditukar semasa log masuk pertama)",
                emel
            );
        }
    }

    Ok(())
}
