//! SAMARA Demo — bukti enjin: produk nipis + satu modul domain.
//!
//! Jalankan (dari root workspace):
//!   cargo run -p samara_demo
//!
//! Lalai: http://127.0.0.1:3501  (port berbeza daripada apps/samara)

mod hello;

use std::{net::SocketAddr, sync::Arc, time::Duration};

use anyhow::Context;
use sqlx::postgres::PgPoolOptions;
use tokio::sync::broadcast;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use samara_core::{
    app::{build_app, env_flag, seed_super_admin, AppConfig, DEFAULT_APP_NAME},
    handlers::auth::dummy_hash,
    middleware::rate_limit::RateLimiter,
    models::NotificationEvent,
    run_migrations,
    services::{
        modules::{self, ModuleSpec},
        oidc::{OidcRuntime, OidcSettings},
        session_store, Mailer,
    },
    state::AppState,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                "samara_demo=debug,samara_core=debug,tower_http=info,sqlx=warn".into()
            }),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let secure = env_flag("SESSION_SECURE");
    let trust_proxy = env_flag("TRUST_PROXY");
    let app_name =
        std::env::var("APP_NAME").unwrap_or_else(|_| format!("{} Demo", DEFAULT_APP_NAME));
    let session_cookie = std::env::var("SESSION_COOKIE").unwrap_or_else(|_| "demo.sid".into());

    let db_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres:postgres@localhost:5432/samara_db".into());

    let db = PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&db_url)
        .await
        .context("Gagal sambung ke PostgreSQL.")?;

    tracing::info!("✅ PostgreSQL disambung.");
    run_migrations(&db).await?;
    tracing::info!("✅ Migrasi selesai.");

    let admin_emel = std::env::var("ADMIN_EMEL").unwrap_or_else(|_| "admin@samara.gov.my".into());
    seed_super_admin(&db, &admin_emel, std::env::var("ADMIN_PASSWORD").ok()).await?;

    let module_flags = modules::register(
        &db,
        &[ModuleSpec {
            kod: hello::KOD,
            nama: "Hello",
            keterangan: "Modul domain contoh (API + halaman)",
            sort_order: 200,
            menu_title: Some("Hello (Demo)"),
            menu_url: Some("/demo/hello"),
            menu_icon: Some("👋"),
            menu_group: None,
            // Modul contoh = operasi pegawai (+ awam jika mahu demo portal), bukan admin.
            roles: &["PEGAWAI", "PENGGUNA_LUARAN"],
        }],
    )
    .await?;
    tracing::info!("✅ Modul didaftarkan.");

    let _ = dummy_hash();
    session_store::spawn_cleanup(db.clone(), Duration::from_secs(600));
    RateLimiter::spawn_cleanup(db.clone(), Duration::from_secs(600));

    let mailer = Mailer::spawn(db.clone());
    let (notif_tx, _) = broadcast::channel::<NotificationEvent>(64);

    let captcha_secret: Vec<u8> = match std::env::var("CAPTCHA_SECRET") {
        Ok(s) if s.len() >= 16 => s.into_bytes(),
        Ok(_) if secure => {
            anyhow::bail!("CAPTCHA_SECRET mesti sekurang-kurangnya 16 aksara dalam mod HTTPS.")
        }
        Err(_) if secure => {
            anyhow::bail!("CAPTCHA_SECRET wajib ditetapkan (≥16 aksara) dalam mod HTTPS.")
        }
        _ => uuid::Uuid::new_v4().to_string().into_bytes(),
    };

    let oidc = match OidcSettings::from_env() {
        Ok(None) => None,
        Ok(Some(settings)) => Some(Arc::new(
            OidcRuntime::discover(settings)
                .await
                .context("OIDC discovery gagal")?,
        )),
        Err(e) => anyhow::bail!("{e}"),
    };

    let state = AppState {
        db,
        login_limiter: Arc::new(RateLimiter::new(10, 60)),
        daftar_limiter: Arc::new(RateLimiter::new(5, 60)),
        forgot_limiter: Arc::new(RateLimiter::new(5, 600)),
        forgot_email_limiter: Arc::new(RateLimiter::new(3, 3600)),
        change_pw_limiter: Arc::new(RateLimiter::new(5, 600)),
        captcha_limiter: Arc::new(RateLimiter::new(30, 60)),
        mailer,
        notif_tx,
        captcha_secret: Arc::new(captcha_secret),
        trust_proxy,
        app_name: app_name.clone(),
        modules: module_flags,
        oidc,
        mfa_enforce_roles: Arc::new(samara_core::app::mfa_enforce_roles_from_env(secure)),
        metrics: Arc::new(samara_core::services::metrics::ProcessMetrics::default()),
        metrics_public: env_flag("METRICS_PUBLIC"),
        dual_control: samara_core::services::dual_control::dual_control_from_env(secure),
    };

    // Jangan guna BIND_ADDR produk — .env dikongsi, demo mesti port sendiri.
    let addr: SocketAddr = std::env::var("DEMO_BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:3501".into())
        .parse()
        .context("DEMO_BIND_ADDR tidak sah")?;
    let allowed_origin =
        std::env::var("DEMO_ALLOWED_ORIGIN").unwrap_or_else(|_| format!("http://{addr}"));

    let cfg = AppConfig {
        secure,
        allowed_origin,
        app_name,
        session_cookie,
    };

    let app = build_app(state, &cfg, hello::router())?;

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("Gagal bind {addr} — pastikan port kosong"))?;
    tracing::info!(
        "🟢 {} berjalan di http://{} — buka /login kemudian /demo/hello",
        cfg.app_name,
        addr
    );

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;

    Ok(())
}
