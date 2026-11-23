//! Carian global — agregat inventori, peminjaman, laporan, dewan.
//! Hormati enable modul + kebenaran `*.lihat` / `*.urus`.

use axum::{
    extract::{Query, State},
    response::Html,
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::FromRow;
use uuid::Uuid;

use samara_core::{
    app::html_page,
    error::AppError,
    middleware::{AuthUser, PageUser},
    services::modules,
    state::AppState,
};

use crate::{dewan, inventori, laporan, peminjaman};

pub const KOD: &str = "cari";

const LIMIT_PER_SUMBER: i64 = 8;
const MIN_Q: usize = 2;

#[derive(Debug, Deserialize)]
pub struct CariQuery {
    pub q: Option<String>,
}

#[derive(Debug, FromRow)]
struct HitRow {
    id:    Uuid,
    tajuk: String,
    sub:   String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/cari", get(page))
        .route("/api/cari", get(cari))
}

async fn page(
    State(s): State<AppState>,
    PageUser(_): PageUser,
) -> Result<Html<String>, AppError> {
    modules::ensure_enabled(&s, KOD)?;
    Ok(html_page(PAGE, &s.app_name))
}

fn boleh_baca(u: &AuthUser, lihat: &str, urus: &str) -> bool {
    u.can(lihat) || u.can(urus) || u.is_super()
}

async fn cari(
    State(s): State<AppState>,
    u: AuthUser,
    Query(q): Query<CariQuery>,
) -> Result<Json<Value>, AppError> {
    modules::ensure_enabled(&s, KOD)?;

    let needle = q.q.as_deref().map(str::trim).unwrap_or("");
    if needle.chars().count() < MIN_Q {
        return Ok(Json(json!({
            "q": needle,
            "results": [],
            "counts": {},
            "ralat": format!("Taip sekurang-kurangnya {MIN_Q} aksara."),
        })));
    }

    let mut results: Vec<Value> = Vec::new();
    let mut counts = json!({});

    if s.modules.is_enabled(inventori::KOD)
        && boleh_baca(&u, inventori::perms::LIHAT, inventori::perms::URUS)
    {
        let rows: Vec<HitRow> = sqlx::query_as(
            r#"SELECT id,
                      nama AS tajuk,
                      (kod || ' · ' || status) AS sub
               FROM inventori_aset
               WHERE nama ILIKE '%' || $1 || '%'
                  OR kod ILIKE '%' || $1 || '%'
                  OR COALESCE(kategori,'') ILIKE '%' || $1 || '%'
                  OR COALESCE(lokasi,'') ILIKE '%' || $1 || '%'
               ORDER BY updated_at DESC
               LIMIT $2"#,
        )
        .bind(needle)
        .bind(LIMIT_PER_SUMBER)
        .fetch_all(&s.db)
        .await?;
        counts["inventori"] = rows.len().into();
        for r in rows {
            results.push(json!({
                "sumber": "inventori",
                "label": "Inventori",
                "id": r.id,
                "tajuk": r.tajuk,
                "sub": r.sub,
                "url": "/inventori",
            }));
        }
    }

    if s.modules.is_enabled(peminjaman::KOD)
        && boleh_baca(&u, peminjaman::perms::LIHAT, peminjaman::perms::URUS)
    {
        let rows: Vec<HitRow> = sqlx::query_as(
            r#"SELECT p.id,
                      (a.nama || ' — ' || p.peminjam) AS tajuk,
                      (a.kod || ' · ' || p.status) AS sub
               FROM peminjaman p
               JOIN inventori_aset a ON a.id = p.aset_id
               WHERE p.peminjam ILIKE '%' || $1 || '%'
                  OR a.kod ILIKE '%' || $1 || '%'
                  OR a.nama ILIKE '%' || $1 || '%'
                  OR COALESCE(p.jabatan,'') ILIKE '%' || $1 || '%'
               ORDER BY p.updated_at DESC
               LIMIT $2"#,
        )
        .bind(needle)
        .bind(LIMIT_PER_SUMBER)
        .fetch_all(&s.db)
        .await?;
        counts["peminjaman"] = rows.len().into();
        for r in rows {
            results.push(json!({
                "sumber": "peminjaman",
                "label": "Peminjaman",
                "id": r.id,
                "tajuk": r.tajuk,
                "sub": r.sub,
                "url": "/peminjaman",
            }));
        }
    }

    if s.modules.is_enabled(laporan::KOD)
        && boleh_baca(&u, laporan::perms::LIHAT, laporan::perms::URUS)
    {
        let rows: Vec<HitRow> = sqlx::query_as(
            r#"SELECT id,
                      nama AS tajuk,
                      (kod || ' · ' || jenis || ' · ' || status) AS sub
               FROM laporan_rekod
               WHERE nama ILIKE '%' || $1 || '%'
                  OR kod ILIKE '%' || $1 || '%'
                  OR COALESCE(tempoh,'') ILIKE '%' || $1 || '%'
               ORDER BY updated_at DESC
               LIMIT $2"#,
        )
        .bind(needle)
        .bind(LIMIT_PER_SUMBER)
        .fetch_all(&s.db)
        .await?;
        counts["laporan"] = rows.len().into();
        for r in rows {
            results.push(json!({
                "sumber": "laporan",
                "label": "Laporan",
                "id": r.id,
                "tajuk": r.tajuk,
                "sub": r.sub,
                "url": "/laporan",
            }));
        }
    }

    if s.modules.is_enabled(dewan::KOD)
        && boleh_baca(&u, dewan::perms::LIHAT, dewan::perms::URUS)
    {
        let rows: Vec<HitRow> = sqlx::query_as(
            r#"SELECT id,
                      nama AS tajuk,
                      (kod || ' · ' || status) AS sub
               FROM dewan_rekod
               WHERE nama ILIKE '%' || $1 || '%'
                  OR kod ILIKE '%' || $1 || '%'
               ORDER BY updated_at DESC
               LIMIT $2"#,
        )
        .bind(needle)
        .bind(LIMIT_PER_SUMBER)
        .fetch_all(&s.db)
        .await?;
        counts["dewan"] = rows.len().into();
        for r in rows {
            results.push(json!({
                "sumber": "dewan",
                "label": "Dewan",
                "id": r.id,
                "tajuk": r.tajuk,
                "sub": r.sub,
                "url": "/dewan",
            }));
        }
    }

    Ok(Json(json!({
        "q": needle,
        "results": results,
        "counts": counts,
    })))
}

const PAGE: &str = include_str!("../templates/cari.html");
