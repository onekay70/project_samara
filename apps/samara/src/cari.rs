//! Carian global — agregat modul domain ikut kebenaran.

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

use crate::{aduan, dokumen, inventori, laporan, notis, peminjaman, penyelenggaraan};

pub const KOD: &str = "cari";
const LIMIT_PER_SUMBER: i64 = 8;
const MIN_Q: usize = 2;

#[derive(Debug, Deserialize)]
pub struct CariQuery {
    pub q: Option<String>,
}

#[derive(Debug, FromRow)]
struct HitRow {
    id: Uuid,
    tajuk: String,
    sub: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/cari", get(page))
        .route("/api/cari", get(cari))
}

async fn page(State(s): State<AppState>, PageUser(_): PageUser) -> Result<Html<String>, AppError> {
    modules::ensure_enabled(&s, KOD).await?;
    Ok(html_page(PAGE, &s.app_name))
}

fn boleh(u: &AuthUser, lihat: &str, urus: &str) -> bool {
    u.can(lihat) || u.can(urus) || u.is_super()
}

async fn cari(
    State(s): State<AppState>,
    u: AuthUser,
    Query(q): Query<CariQuery>,
) -> Result<Json<Value>, AppError> {
    modules::ensure_enabled(&s, KOD).await?;
    let enabled_modules = modules::ModuleFlags::from_db(&s.db).await?;
    let needle = q.q.as_deref().map(str::trim).unwrap_or("");
    if needle.chars().count() < MIN_Q {
        return Ok(Json(json!({
            "q": needle, "results": [], "counts": {},
            "ralat": format!("Taip sekurang-kurangnya {MIN_Q} aksara."),
        })));
    }

    let mut results: Vec<Value> = Vec::new();
    let mut counts = json!({});

    if enabled_modules.is_enabled(inventori::KOD)
        && boleh(&u, inventori::perms::LIHAT, inventori::perms::URUS)
    {
        let rows: Vec<HitRow> = sqlx::query_as(
            r#"SELECT id, nama AS tajuk, (kod || ' · ' || status) AS sub FROM inventori_aset
               WHERE nama ILIKE '%'||$1||'%' OR kod ILIKE '%'||$1||'%'
               ORDER BY updated_at DESC LIMIT $2"#,
        )
        .bind(needle)
        .bind(LIMIT_PER_SUMBER)
        .fetch_all(&s.db)
        .await?;
        counts["inventori"] = rows.len().into();
        for r in rows {
            results.push(json!({ "sumber": "inventori", "label": "Inventori", "id": r.id, "tajuk": r.tajuk, "sub": r.sub, "url": "/inventori" }));
        }
    }

    if enabled_modules.is_enabled(peminjaman::KOD)
        && boleh(&u, peminjaman::perms::LIHAT, peminjaman::perms::URUS)
    {
        let rows: Vec<HitRow> = sqlx::query_as(
            r#"SELECT p.id, (a.nama || ' — ' || p.peminjam) AS tajuk, (a.kod || ' · ' || p.status) AS sub
               FROM peminjaman p JOIN inventori_aset a ON a.id = p.aset_id
               WHERE p.peminjam ILIKE '%'||$1||'%' OR a.kod ILIKE '%'||$1||'%' OR a.nama ILIKE '%'||$1||'%'
               ORDER BY p.updated_at DESC LIMIT $2"#,
        ).bind(needle).bind(LIMIT_PER_SUMBER).fetch_all(&s.db).await?;
        counts["peminjaman"] = rows.len().into();
        for r in rows {
            results.push(json!({ "sumber": "peminjaman", "label": "Peminjaman", "id": r.id, "tajuk": r.tajuk, "sub": r.sub, "url": "/peminjaman" }));
        }
    }

    if enabled_modules.is_enabled(laporan::KOD)
        && boleh(&u, laporan::perms::LIHAT, laporan::perms::URUS)
    {
        let rows: Vec<HitRow> = sqlx::query_as(
            r#"SELECT id, nama AS tajuk, (kod || ' · ' || status) AS sub FROM laporan_rekod
               WHERE nama ILIKE '%'||$1||'%' OR kod ILIKE '%'||$1||'%'
               ORDER BY updated_at DESC LIMIT $2"#,
        )
        .bind(needle)
        .bind(LIMIT_PER_SUMBER)
        .fetch_all(&s.db)
        .await?;
        counts["laporan"] = rows.len().into();
        for r in rows {
            results.push(json!({ "sumber": "laporan", "label": "Laporan", "id": r.id, "tajuk": r.tajuk, "sub": r.sub, "url": "/laporan" }));
        }
    }

    if enabled_modules.is_enabled(penyelenggaraan::KOD)
        && boleh(
            &u,
            penyelenggaraan::perms::LIHAT,
            penyelenggaraan::perms::URUS,
        )
    {
        let rows: Vec<HitRow> = sqlx::query_as(
            r#"SELECT id, tajuk, (jenis || ' · ' || status) AS sub FROM penyelenggaraan
               WHERE tajuk ILIKE '%'||$1||'%' ORDER BY updated_at DESC LIMIT $2"#,
        )
        .bind(needle)
        .bind(LIMIT_PER_SUMBER)
        .fetch_all(&s.db)
        .await?;
        counts["penyelenggaraan"] = rows.len().into();
        for r in rows {
            results.push(json!({ "sumber": "penyelenggaraan", "label": "Penyelenggaraan", "id": r.id, "tajuk": r.tajuk, "sub": r.sub, "url": "/penyelenggaraan" }));
        }
    }

    if enabled_modules.is_enabled(notis::KOD) && boleh(&u, notis::perms::LIHAT, notis::perms::URUS)
    {
        let rows: Vec<HitRow> = sqlx::query_as(
            r#"SELECT id, tajuk, (prioriti || ' · ' || status) AS sub FROM notis_dalaman
               WHERE tajuk ILIKE '%'||$1||'%' ORDER BY updated_at DESC LIMIT $2"#,
        )
        .bind(needle)
        .bind(LIMIT_PER_SUMBER)
        .fetch_all(&s.db)
        .await?;
        counts["notis"] = rows.len().into();
        for r in rows {
            results.push(json!({ "sumber": "notis", "label": "Notis", "id": r.id, "tajuk": r.tajuk, "sub": r.sub, "url": "/notis" }));
        }
    }

    if enabled_modules.is_enabled(aduan::KOD)
        && (u.can(aduan::perms::LIHAT)
            || u.can(aduan::perms::URUS)
            || u.can(aduan::perms::HANTAR)
            || u.is_super())
    {
        let own = !(u.can(aduan::perms::URUS) || u.is_super());
        let rows: Vec<HitRow> = sqlx::query_as(
            r#"SELECT id, tajuk, (kategori || ' · ' || status) AS sub FROM aduan
               WHERE tajuk ILIKE '%'||$1||'%'
                 AND (NOT $3 OR created_by = $2)
               ORDER BY updated_at DESC LIMIT $4"#,
        )
        .bind(needle)
        .bind(u.id)
        .bind(own)
        .bind(LIMIT_PER_SUMBER)
        .fetch_all(&s.db)
        .await?;
        counts["aduan"] = rows.len().into();
        for r in rows {
            results.push(json!({ "sumber": "aduan", "label": "Aduan", "id": r.id, "tajuk": r.tajuk, "sub": r.sub, "url": "/aduan" }));
        }
    }

    if enabled_modules.is_enabled(dokumen::KOD)
        && boleh(&u, dokumen::perms::LIHAT, dokumen::perms::URUS)
    {
        let awam = !(u.can(dokumen::perms::URUS) || u.is_super());
        let rows: Vec<HitRow> = sqlx::query_as(
            r#"SELECT id, tajuk, (skop || ' · ' || status) AS sub FROM dokumen
               WHERE tajuk ILIKE '%'||$1||'%'
                 AND (NOT $2 OR (skop = 'AWAM' AND status = 'AKTIF'))
               ORDER BY updated_at DESC LIMIT $3"#,
        )
        .bind(needle)
        .bind(awam)
        .bind(LIMIT_PER_SUMBER)
        .fetch_all(&s.db)
        .await?;
        counts["dokumen"] = rows.len().into();
        for r in rows {
            results.push(json!({ "sumber": "dokumen", "label": "Dokumen", "id": r.id, "tajuk": r.tajuk, "sub": r.sub, "url": "/dokumen" }));
        }
    }

    Ok(Json(
        json!({ "q": needle, "results": results, "counts": counts }),
    ))
}

const PAGE: &str = include_str!("../templates/cari.html");
