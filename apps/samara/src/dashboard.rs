//! Dashboard domain — ringkasan inventori, peminjaman, aduan & penyelenggaraan.

use axum::{extract::State, response::Html, routing::get, Json, Router};
use chrono::Utc;
use serde_json::{json, Value};

use samara_core::{
    app::html_page,
    error::AppError,
    middleware::{AuthUser, PageUser},
    services::modules,
    state::AppState,
};

pub const KOD: &str = "dashboard";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/dashboard", get(page))
        .route("/api/dashboard/ringkas", get(ringkas))
}

async fn page(State(s): State<AppState>, PageUser(_): PageUser) -> Result<Html<String>, AppError> {
    modules::ensure_enabled(&s, KOD).await?;
    Ok(html_page(PAGE, &s.app_name))
}

async fn ringkas(State(s): State<AppState>, u: AuthUser) -> Result<Json<Value>, AppError> {
    modules::ensure_enabled(&s, KOD).await?;
    if !(u.has_role("PEGAWAI") || u.is_admin()) {
        return Err(AppError::Forbidden);
    }

    let inv_total: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM inventori_aset")
        .fetch_one(&s.db)
        .await?;
    let inv_aktif: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM inventori_aset WHERE status = 'AKTIF'")
            .fetch_one(&s.db)
            .await?;
    let inv_pinjam: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM inventori_aset WHERE status = 'DIPINJAM'")
            .fetch_one(&s.db)
            .await?;

    let pinjam_aktif: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM peminjaman WHERE status = 'DIPINJAM'")
            .fetch_one(&s.db)
            .await?;
    let pinjam_tempah: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM peminjaman WHERE status IN ('TEMPAHAN','DILULUSKAN')")
            .fetch_one(&s.db)
            .await?;
    let pinjam_lewat: (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*) FROM peminjaman
           WHERE status = 'DIPINJAM'
             AND tarikh_jangka_pulang IS NOT NULL
             AND tarikh_jangka_pulang < CURRENT_DATE"#,
    )
    .fetch_one(&s.db)
    .await?;
    let pinjam_pulang: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM peminjaman WHERE status = 'DIPULANGKAN'")
            .fetch_one(&s.db)
            .await?;

    let aduan_baru: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM aduan WHERE status = 'BARU'")
        .fetch_one(&s.db)
        .await?;
    let aduan_proses: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM aduan WHERE status = 'SEDANG_DIPROSES'")
            .fetch_one(&s.db)
            .await?;
    let selenggara_buka: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM penyelenggaraan WHERE status IN ('DIRANCANG','BERJALAN')",
    )
    .fetch_one(&s.db)
    .await?;

    Ok(Json(json!({
        "inventori": {
            "jumlah": inv_total.0,
            "aktif": inv_aktif.0,
            "dipinjam": inv_pinjam.0,
        },
        "peminjaman": {
            "aktif": pinjam_aktif.0,
            "tempahan": pinjam_tempah.0,
            "lewat": pinjam_lewat.0,
            "dipulangkan": pinjam_pulang.0,
        },
        "aduan": {
            "baru": aduan_baru.0,
            "diproses": aduan_proses.0,
        },
        "penyelenggaraan": {
            "terbuka": selenggara_buka.0,
        },
        "dikemas_kini": Utc::now().to_rfc3339(),
    })))
}

const PAGE: &str = include_str!("../templates/dashboard.html");
