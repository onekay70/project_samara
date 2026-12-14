use std::{net::SocketAddr, sync::Arc, time::Duration};

use anyhow::Context;
use sqlx::postgres::PgPoolOptions;
use tokio::sync::broadcast;
use tower_http::services::ServeDir;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use samara::{
    aduan, cari, dashboard, dokumen, integrasi, inventori, laporan, notis, peminjaman,
    penyelenggaraan, portal,
};
use samara_core::{
    app::{
        build_app, env_flag, seed_super_admin, AppConfig, DEFAULT_APP_NAME, DEFAULT_SESSION_COOKIE,
    },
    bridge_app_migrations,
    handlers::auth::dummy_hash,
    middleware::rate_limit::RateLimiter,
    models::NotificationEvent,
    run_app_migrations, run_migrations,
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

    let json_logs = env_flag("LOG_JSON")
        || std::env::var("RUST_LOG_FORMAT")
            .map(|v| v.eq_ignore_ascii_case("json"))
            .unwrap_or(false);
    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        if json_logs {
            "samara=info,samara_core=info,tower_http=info,sqlx=warn".into()
        } else {
            "samara=debug,samara_core=debug,tower_http=info,sqlx=warn".into()
        }
    });
    if json_logs {
        tracing_subscriber::registry()
            .with(env_filter)
            .with(tracing_subscriber::fmt::layer().json())
            .init();
    } else {
        tracing_subscriber::registry()
            .with(env_filter)
            .with(tracing_subscriber::fmt::layer())
            .init();
    }

    let secure = env_flag("SESSION_SECURE");
    let trust_proxy = env_flag("TRUST_PROXY");
    let allowed_origin =
        std::env::var("ALLOWED_ORIGIN").unwrap_or_else(|_| "http://127.0.0.1:3500".into());
    if allowed_origin.to_ascii_lowercase().starts_with("https://") && !secure {
        anyhow::bail!(
            "ALLOWED_ORIGIN ialah HTTPS tetapi SESSION_SECURE=false. \
             Tetapkan SESSION_SECURE=true untuk produksi HTTPS."
        );
    }
    if secure {
        match samara_core::services::secrets::env_or_file("INTEGRATION_SECRET_KEY") {
            Some(s) if s.len() >= 32 => {}
            _ => anyhow::bail!(
                "INTEGRATION_SECRET_KEY (≥32 aksara) wajib apabila SESSION_SECURE=true \
                 (eny Lucifer rahsia webhook). Sokong INTEGRATION_SECRET_KEY_FILE."
            ),
        }
        // Elak seed admin dengan kata laluan lemah/lalai dalam produksi.
        if let Some(pw) = samara_core::services::secrets::env_or_file("ADMIN_PASSWORD") {
            if pw.len() < 12 {
                anyhow::bail!(
                    "ADMIN_PASSWORD terlalu pendek (<12) apabila SESSION_SECURE=true. \
                     Kosongkan untuk jana rawak, atau guna kata laluan kuat."
                );
            }
        }
    }
    let mfa_enforce_roles = samara_core::app::mfa_enforce_roles_from_env(secure);
    if !mfa_enforce_roles.is_empty() {
        tracing::info!(
            roles = %mfa_enforce_roles.join(","),
            "MFA TOTP wajib untuk peranan tersenarai"
        );
    }
    let dual_control = samara_core::services::dual_control::dual_control_from_env(secure);
    if dual_control {
        tracing::info!("Dual-control aktif untuk purge audit / lupus retensi");
    }
    let app_name = std::env::var("APP_NAME").unwrap_or_else(|_| DEFAULT_APP_NAME.into());
    let session_cookie =
        std::env::var("SESSION_COOKIE").unwrap_or_else(|_| DEFAULT_SESSION_COOKIE.into());

    let db_url = samara_core::services::secrets::env_or_file("DATABASE_URL")
        .unwrap_or_else(|| "postgres://postgres:postgres@localhost:5432/samara_db".into());

    let db = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&db_url)
        .await
        .context("Gagal sambung ke PostgreSQL.")?;

    tracing::info!("✅ PostgreSQL disambung.");
    // Domain dulu di-bridge keluar `_sqlx_migrations`, baru migrasi enjin,
    // kemudian terapkan migrasi domain yang belum ada.
    let app_migrator = sqlx::migrate!("./migrations");
    bridge_app_migrations(&db, &app_migrator).await?;
    run_migrations(&db).await?;
    run_app_migrations(&db, &app_migrator).await?;
    tracing::info!("✅ Migrasi selesai.");

    let admin_emel = samara_core::services::secrets::env_or_file("ADMIN_EMEL")
        .unwrap_or_else(|| "admin@samara.gov.my".into());
    seed_super_admin(
        &db,
        &admin_emel,
        samara_core::services::secrets::env_or_file("ADMIN_PASSWORD"),
    )
    .await?;

    // Kumpulan sidebar bertingkat (induk → anak)
    // Menu domain → PEGAWAI / PENGGUNA_LUARAN (bukan SUPER_ADMIN).
    // SUPER_ADMIN kekal nampak semua melalui kebenaran `*` dalam build_menu_tree.
    modules::sync_menu_groups(
        &db,
        &[
            modules::MenuGroupSpec {
                key: "portal",
                title: "Portal Saya",
                icon: "🏠",
                sort_order: 50,
                roles: &["PENGGUNA_LUARAN"],
            },
            modules::MenuGroupSpec {
                key: "utama",
                title: "Utama",
                icon: "🏠",
                sort_order: 100,
                roles: &["PEGAWAI"],
            },
            modules::MenuGroupSpec {
                key: "aset",
                title: "Aset",
                icon: "📦",
                sort_order: 200,
                roles: &["PEGAWAI", "PENGGUNA_LUARAN"],
            },
            modules::MenuGroupSpec {
                key: "operasi",
                title: "Operasi",
                icon: "🗂️",
                sort_order: 300,
                roles: &["PEGAWAI", "PENGGUNA_LUARAN"],
            },
            modules::MenuGroupSpec {
                key: "laporan",
                title: "Laporan & Carian",
                icon: "📑",
                sort_order: 400,
                roles: &["PEGAWAI"],
            },
            modules::MenuGroupSpec {
                key: "sistem",
                title: "Sistem",
                icon: "⚙️",
                sort_order: 500,
                roles: &["SUPER_ADMIN"],
            },
        ],
    )
    .await?;

    let module_flags = modules::register(
        &db,
        &[
            ModuleSpec {
                kod: portal::KOD,
                nama: "Portal Awam",
                keterangan: "Laman utama pengguna luaran",
                sort_order: 55,
                menu_title: Some("Dashboard"),
                menu_url: Some("/portal/dashboard"),
                menu_icon: Some("📊"),
                menu_group: Some("portal"),
                roles: &["PENGGUNA_LUARAN"],
            },
            ModuleSpec {
                kod: dashboard::KOD,
                nama: "Dashboard",
                keterangan: "Ringkasan inventori, peminjaman, aduan & penyelenggaraan",
                sort_order: 110,
                menu_title: Some("Dashboard"),
                menu_url: Some("/dashboard"),
                menu_icon: Some("📊"),
                menu_group: Some("utama"),
                roles: &["PEGAWAI"],
            },
            ModuleSpec {
                kod: inventori::KOD,
                nama: "Inventori",
                keterangan: "Pengurusan aset inventori (CRUD + carian)",
                sort_order: 210,
                menu_title: Some("Senarai Aset"),
                menu_url: Some("/inventori"),
                menu_icon: Some("📦"),
                menu_group: Some("aset"),
                roles: &["PEGAWAI"],
            },
            ModuleSpec {
                kod: peminjaman::KOD,
                nama: "Peminjaman",
                keterangan: "Tempahan & pinjaman aset — awam hantar, pegawai urus",
                sort_order: 220,
                menu_title: Some("Peminjaman"),
                menu_url: Some("/peminjaman"),
                menu_icon: Some("🔄"),
                menu_group: Some("aset"),
                roles: &["PEGAWAI", "PENGGUNA_LUARAN"],
            },
            ModuleSpec {
                kod: penyelenggaraan::KOD,
                nama: "Penyelenggaraan",
                keterangan: "Jadual & rekod penyelenggaraan aset (dalaman)",
                sort_order: 230,
                menu_title: Some("Penyelenggaraan"),
                menu_url: Some("/penyelenggaraan"),
                menu_icon: Some("🔧"),
                menu_group: Some("aset"),
                roles: &["PEGAWAI"],
            },
            ModuleSpec {
                kod: aduan::KOD,
                nama: "Aduan",
                keterangan: "Aduan/permintaan — awam hantar, pegawai urus",
                sort_order: 310,
                menu_title: Some("Aduan"),
                menu_url: Some("/aduan"),
                menu_icon: Some("📩"),
                menu_group: Some("operasi"),
                roles: &["PEGAWAI", "PENGGUNA_LUARAN"],
            },
            ModuleSpec {
                kod: notis::KOD,
                nama: "Notis",
                keterangan: "Pengumuman dalaman untuk staf",
                sort_order: 320,
                menu_title: Some("Notis"),
                menu_url: Some("/notis"),
                menu_icon: Some("📢"),
                menu_group: Some("operasi"),
                roles: &["PEGAWAI"],
            },
            ModuleSpec {
                kod: dokumen::KOD,
                nama: "Dokumen",
                keterangan: "Metadata fail — dalaman/awam",
                sort_order: 330,
                menu_title: Some("Dokumen"),
                menu_url: Some("/dokumen"),
                menu_icon: Some("📁"),
                menu_group: Some("operasi"),
                roles: &["PEGAWAI", "PENGGUNA_LUARAN"],
            },
            ModuleSpec {
                kod: laporan::KOD,
                nama: "Laporan",
                keterangan: "Daftar laporan rasmi (jenis, tempoh, CSV)",
                sort_order: 410,
                menu_title: Some("Laporan"),
                menu_url: Some("/laporan"),
                menu_icon: Some("📑"),
                menu_group: Some("laporan"),
                roles: &["PEGAWAI"],
            },
            ModuleSpec {
                kod: cari::KOD,
                nama: "Carian",
                keterangan: "Carian global merentas modul domain",
                sort_order: 420,
                menu_title: Some("Carian"),
                menu_url: Some("/cari"),
                menu_icon: Some("🔍"),
                menu_group: Some("laporan"),
                roles: &["PEGAWAI"],
            },
            ModuleSpec {
                kod: integrasi::KOD_ADMIN,
                nama: "Integrasi",
                keterangan: "Klien API key & webhook — pentadbiran",
                sort_order: 505,
                menu_title: Some("Integrasi"),
                menu_url: Some("/admin/integrasi"),
                menu_icon: Some("🔌"),
                menu_group: Some("sistem"),
                roles: &["SUPER_ADMIN"],
            },
            ModuleSpec {
                kod: integrasi::KOD,
                nama: "API Docs",
                keterangan: "OpenAPI / Swagger — alat pentadbiran",
                sort_order: 510,
                menu_title: Some("API Docs"),
                menu_url: Some("/docs-api"),
                menu_icon: Some("📘"),
                menu_group: Some("sistem"),
                roles: &["SUPER_ADMIN"],
            },
        ],
    )
    .await?;
    tracing::info!("✅ Modul domain didaftarkan.");

    let _ = dummy_hash();
    session_store::spawn_cleanup(db.clone(), Duration::from_secs(600));
    RateLimiter::spawn_cleanup(db.clone(), Duration::from_secs(600));

    let mailer = Mailer::spawn(db.clone());
    let (notif_tx, _) = broadcast::channel::<NotificationEvent>(256);
    peminjaman::spawn_lewat_watcher(db.clone(), notif_tx.clone());

    let captcha_secret: Vec<u8> =
        match samara_core::services::secrets::env_or_file("CAPTCHA_SECRET") {
            Some(s) if s.len() >= 16 => s.into_bytes(),
            Some(_) if secure => {
                anyhow::bail!("CAPTCHA_SECRET mesti sekurang-kurangnya 16 aksara dalam mod HTTPS.")
            }
            Some(_) => {
                tracing::warn!(
                    "⚠️  CAPTCHA_SECRET terlalu pendek (<16 aksara) — guna rahsia rawak sementara."
                );
                uuid::Uuid::new_v4().to_string().into_bytes()
            }
            None => {
                if secure {
                    anyhow::bail!(
                        "CAPTCHA_SECRET wajib ditetapkan (≥16 aksara) dalam mod HTTPS \
                     (atau CAPTCHA_SECRET_FILE)."
                    );
                }
                uuid::Uuid::new_v4().to_string().into_bytes()
            }
        };

    let oidc = match OidcSettings::from_env() {
        Ok(None) => {
            tracing::info!("OIDC SSO dinyahaktif (env kosong).");
            None
        }
        Ok(Some(settings)) => {
            tracing::info!(issuer = %settings.issuer, "OIDC discovery…");
            Some(Arc::new(
                OidcRuntime::discover(settings)
                    .await
                    .context("OIDC discovery gagal")?,
            ))
        }
        Err(e) => anyhow::bail!("{e}"),
    };

    let state = AppState {
        db,
        login_limiter: Arc::new(RateLimiter::new(
            std::env::var("LOGIN_RATE_LIMIT_MAX")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(10),
            std::env::var("LOGIN_RATE_LIMIT_WINDOW")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(60),
        )),
        daftar_limiter: Arc::new(RateLimiter::new(5, 60)),
        forgot_limiter: Arc::new(RateLimiter::new(5, 600)),
        forgot_email_limiter: Arc::new(RateLimiter::new(3, 3600)),
        change_pw_limiter: Arc::new(RateLimiter::new(5, 600)),
        captcha_limiter: Arc::new(RateLimiter::new(
            std::env::var("CAPTCHA_RATE_LIMIT_MAX")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(30),
            std::env::var("CAPTCHA_RATE_LIMIT_WINDOW")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(60),
        )),
        mailer,
        notif_tx,
        captcha_secret: Arc::new(captcha_secret),
        trust_proxy,
        app_name: app_name.clone(),
        modules: module_flags,
        oidc,
        mfa_enforce_roles: Arc::new(mfa_enforce_roles),
        metrics: Arc::new(samara_core::services::metrics::ProcessMetrics::default()),
        metrics_public: env_flag("METRICS_PUBLIC"),
        dual_control,
    };

    let cfg = AppConfig {
        secure,
        allowed_origin,
        app_name,
        session_cookie,
    };

    let app_static = std::env::var("SAMARA_APP_STATIC")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/static").into());
    let extra = cari::router()
        .merge(dashboard::router())
        .merge(portal::router())
        .merge(inventori::router())
        .merge(peminjaman::router())
        .merge(laporan::router())
        .merge(penyelenggaraan::router())
        .merge(notis::router())
        .merge(aduan::router())
        .merge(dokumen::router())
        .merge(integrasi::router());
    let app = build_app(state, &cfg, extra)?.nest_service("/app-static", ServeDir::new(app_static));

    let addr: SocketAddr = std::env::var("BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:3500".into())
        .parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(
        "🟢 {} berjalan di http://{} — /api/docs · /dashboard · /inventori · /peminjaman",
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
