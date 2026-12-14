//! Modul domain: Peminjaman aset — tempahan, kelulusan, pinjam/pulang.
//! Gate modul + `peminjaman.lihat` / `peminjaman.hantar` / `peminjaman.urus`;
//! awam (hantar) = rekod sendiri sahaja; pegawai (urus) = penuh.

use std::time::Duration;

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::get,
    Json, Router,
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{FromRow, PgPool};
use tokio::sync::broadcast;
use uuid::Uuid;

use samara_core::{
    app::html_page,
    error::AppError,
    middleware::{audit_admin, AuthUser, ClientCtx, PageUser},
    models::NotificationEvent,
    services::notifications as notif_svc,
    services::{csv::safe_cell as csv_cell, modules},
    state::AppState,
};

pub const KOD: &str = "peminjaman";

pub mod perms {
    pub const LIHAT: &str = "peminjaman.lihat";
    pub const HANTAR: &str = "peminjaman.hantar";
    pub const URUS: &str = "peminjaman.urus";
}

const STATUSES: &[&str] = &[
    "TEMPAHAN",
    "DILULUSKAN",
    "DIPINJAM",
    "DIPULANGKAN",
    "DIBATALKAN",
    "DITOLAK",
];
const AUDIT_MOD: &str = "PEMINJAMAN";

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Peminjaman {
    pub id: Uuid,
    pub aset_id: Uuid,
    pub aset_kod: String,
    pub aset_nama: String,
    pub peminjam: String,
    pub jabatan: Option<String>,
    pub tarikh_pinjam: NaiveDate,
    pub tarikh_jangka_pulang: Option<NaiveDate>,
    pub tarikh_pulang: Option<NaiveDate>,
    pub status: String,
    pub catatan: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct AsetRingkas {
    pub id: Uuid,
    pub kod: String,
    pub nama: String,
    pub status: String,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Tindakan {
    pub id: Uuid,
    pub dari_status: Option<String>,
    pub ke_status: String,
    pub catatan: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    #[serde(default = "d_page")]
    pub page: i64,
    #[serde(default = "d_pp")]
    pub per_page: i64,
    pub q: Option<String>,
    pub status: Option<String>,
}
fn d_page() -> i64 {
    1
}
fn d_pp() -> i64 {
    10
}

#[derive(Debug, Deserialize)]
pub struct CreatePinjam {
    pub aset_id: Uuid,
    pub peminjam: String,
    pub jabatan: Option<String>,
    pub tarikh_pinjam: Option<NaiveDate>,
    pub tarikh_jangka_pulang: Option<NaiveDate>,
    pub catatan: Option<String>,
    /// `true` = terus DIPINJAM (bypass tempahan); default = TEMPAHAN.
    #[serde(default)]
    pub segera: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdatePinjam {
    pub peminjam: Option<String>,
    pub jabatan: Option<String>,
    pub tarikh_jangka_pulang: Option<NaiveDate>,
    pub status: Option<String>,
    pub catatan: Option<String>,
    pub catatan_tindakan: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/peminjaman", get(page))
        .route("/api/peminjaman", get(list).post(create))
        .route("/api/peminjaman/export.csv", get(export_csv))
        .route("/api/peminjaman/aset-tersedia", get(aset_tersedia))
        .route("/api/peminjaman/lewat", get(list_lewat))
        .route("/api/peminjaman/:id/tindakan", get(list_tindakan))
        .route(
            "/api/peminjaman/:id",
            get(get_one).patch(update).delete(delete),
        )
}

/// Poll pinjaman lewat dan siar `DomainAlert` melalui SSE (dedup mengikut set id).
pub fn spawn_lewat_watcher(db: PgPool, notif: broadcast::Sender<NotificationEvent>) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(300));
        let mut last_key = String::new();
        loop {
            tick.tick().await;
            match fetch_lewat(&db).await {
                Ok(rows) if !rows.is_empty() => {
                    let key: String = rows
                        .iter()
                        .map(|r| r.id.to_string())
                        .collect::<Vec<_>>()
                        .join(",");
                    if key == last_key {
                        continue;
                    }
                    last_key = key;
                    let n = rows.len();
                    let sample: Vec<String> = rows
                        .iter()
                        .take(3)
                        .map(|r| format!("{} ({})", r.aset_kod, r.peminjam))
                        .collect();
                    let body = if n <= 3 {
                        sample.join(", ")
                    } else {
                        format!("{}, … (+{} lagi)", sample.join(", "), n - 3)
                    };
                    let title = format!("{n} pinjaman lewat");
                    let _ = notif_svc::persist_domain_alert(&db, &title, &body).await;
                    let _ = notif.send(NotificationEvent::DomainAlert {
                        title,
                        body,
                        at: Utc::now(),
                    });
                    let _ = notif.send(NotificationEvent::InboxChanged { at: Utc::now() });
                }
                Ok(_) => {
                    last_key.clear();
                }
                Err(e) => tracing::warn!("semakan pinjaman lewat gagal: {e}"),
            }
        }
    });
}

async fn fetch_lewat(db: &PgPool) -> Result<Vec<Peminjaman>, sqlx::Error> {
    sqlx::query_as(&format!(
        "{SELECT}
         WHERE p.status = 'DIPINJAM'
           AND p.tarikh_jangka_pulang IS NOT NULL
           AND p.tarikh_jangka_pulang < CURRENT_DATE
         ORDER BY p.tarikh_jangka_pulang ASC
         LIMIT 50"
    ))
    .fetch_all(db)
    .await
}

fn clean(s: &str) -> String {
    s.trim().to_owned()
}

fn validate_status(s: &str) -> Result<(), AppError> {
    if STATUSES.contains(&s) {
        Ok(())
    } else {
        Err(AppError::BadRequest("Status peminjaman tidak sah.".into()))
    }
}

/// Aliran: TEMPAHAN → DILULUSKAN / DITOLAK / DIBATALKAN
///          DILULUSKAN → DIPINJAM / DIBATALKAN
///          DIPINJAM → DIPULANGKAN / DIBATALKAN
fn boleh_tukar_status(dari: &str, ke: &str) -> bool {
    if dari == ke {
        return true;
    }
    matches!(
        (dari, ke),
        ("TEMPAHAN", "DILULUSKAN")
            | ("TEMPAHAN", "DITOLAK")
            | ("TEMPAHAN", "DIBATALKAN")
            | ("DILULUSKAN", "DIPINJAM")
            | ("DILULUSKAN", "DIBATALKAN")
            | ("DIPINJAM", "DIPULANGKAN")
            | ("DIPINJAM", "DIBATALKAN")
    )
}

fn is_workflow_aktif(status: &str) -> bool {
    matches!(status, "TEMPAHAN" | "DILULUSKAN" | "DIPINJAM")
}

async fn gate(s: &AppState) -> Result<(), AppError> {
    modules::ensure_enabled(s, KOD).await
}

fn is_pengurus(u: &AuthUser) -> bool {
    u.can(perms::URUS) || u.is_super()
}

fn boleh_baca(u: &AuthUser) -> bool {
    u.can(perms::LIHAT) || u.can(perms::HANTAR) || is_pengurus(u)
}

fn boleh_hantar(u: &AuthUser) -> bool {
    u.can(perms::HANTAR) || is_pengurus(u)
}

fn require_lihat(u: &AuthUser) -> Result<(), AppError> {
    if boleh_baca(u) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

fn require_urus(u: &AuthUser) -> Result<(), AppError> {
    if is_pengurus(u) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

fn require_hantar(u: &AuthUser) -> Result<(), AppError> {
    if boleh_hantar(u) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

async fn notify(s: &AppState, title: String, body: String) {
    let _ = notif_svc::emit_domain_alert(s, title, body).await;
}

async fn log_tindakan(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    peminjaman_id: Uuid,
    oleh: Uuid,
    dari: Option<&str>,
    ke: &str,
    catatan: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"INSERT INTO peminjaman_tindakan (peminjaman_id, oleh, dari_status, ke_status, catatan)
           VALUES ($1,$2,$3,$4,$5)"#,
    )
    .bind(peminjaman_id)
    .bind(oleh)
    .bind(dari)
    .bind(ke)
    .bind(catatan)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

const SELECT: &str = r#"
    SELECT p.id, p.aset_id, a.kod AS aset_kod, a.nama AS aset_nama,
           p.peminjam, p.jabatan, p.tarikh_pinjam, p.tarikh_jangka_pulang,
           p.tarikh_pulang, p.status, p.catatan, p.created_by,
           p.created_at, p.updated_at
    FROM peminjaman p
    JOIN inventori_aset a ON a.id = p.aset_id
"#;

async fn page(State(s): State<AppState>, PageUser(_): PageUser) -> Result<Html<String>, AppError> {
    gate(&s).await?;
    Ok(html_page(PAGE, &s.app_name))
}

async fn list(
    State(s): State<AppState>,
    u: AuthUser,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, AppError> {
    gate(&s).await?;
    require_lihat(&u)?;
    let page = q.page.max(1);
    let pp = q.per_page.clamp(1, 50);
    let offset = (page - 1) * pp;
    let needle = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let status = q.status.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if let Some(st) = status {
        validate_status(st)?;
    }
    let scope = samara_core::services::jabatan_scope::ScopeParams::resolve(&u, is_pengurus(&u));
    let scope_sql = samara_core::services::jabatan_scope::sql_and_created_by_col("p.created_by", 3);
    let (own, oid, unit, jab) = samara_core::services::jabatan_scope::scope_binds(&scope);

    let (total,): (i64,) = sqlx::query_as(&format!(
        "SELECT COUNT(*) FROM peminjaman p
           JOIN inventori_aset a ON a.id = p.aset_id
           WHERE ($1::text IS NULL
                  OR p.peminjam ILIKE '%' || $1 || '%'
                  OR COALESCE(p.jabatan,'') ILIKE '%' || $1 || '%'
                  OR a.kod ILIKE '%' || $1 || '%'
                  OR a.nama ILIKE '%' || $1 || '%')
             AND ($2::text IS NULL OR p.status = $2)
             {scope_sql}"
    ))
    .bind(needle)
    .bind(status)
    .bind(own)
    .bind(oid)
    .bind(unit)
    .bind(jab.as_deref())
    .fetch_one(&s.db)
    .await?;

    let sql = format!(
        "{SELECT}
         WHERE ($1::text IS NULL
                OR p.peminjam ILIKE '%' || $1 || '%'
                OR COALESCE(p.jabatan,'') ILIKE '%' || $1 || '%'
                OR a.kod ILIKE '%' || $1 || '%'
                OR a.nama ILIKE '%' || $1 || '%')
           AND ($2::text IS NULL OR p.status = $2)
           {scope_sql}
         ORDER BY p.tarikh_pinjam DESC, p.created_at DESC
         LIMIT $7 OFFSET $8"
    );
    let rows: Vec<Peminjaman> = sqlx::query_as(&sql)
        .bind(needle)
        .bind(status)
        .bind(own)
        .bind(oid)
        .bind(unit)
        .bind(jab.as_deref())
        .bind(pp)
        .bind(offset)
        .fetch_all(&s.db)
        .await?;

    let pages = ((total as f64) / (pp as f64)).ceil() as i64;
    Ok(Json(json!({
        "data": rows,
        "page": page,
        "per_page": pp,
        "total": total,
        "total_pages": pages.max(1),
        "boleh_urus": is_pengurus(&u),
        "boleh_hantar": boleh_hantar(&u),
        "saya_id": u.id,
    })))
}

async fn list_lewat(State(s): State<AppState>, u: AuthUser) -> Result<Json<Value>, AppError> {
    gate(&s).await?;
    require_urus(&u)?;
    let data = fetch_lewat(&s.db).await?;
    Ok(Json(json!({ "data": data, "total": data.len() })))
}

async fn get_one(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Peminjaman>, AppError> {
    gate(&s).await?;
    require_lihat(&u)?;
    let sql = format!("{SELECT} WHERE p.id = $1");
    let row: Option<Peminjaman> = sqlx::query_as(&sql).bind(id).fetch_optional(&s.db).await?;
    let row = row.ok_or(AppError::NotFound)?;
    let created_by = row.created_by.unwrap_or(Uuid::nil());
    let cj = samara_core::services::jabatan_scope::creator_jabatan(&s.db, created_by).await?;
    samara_core::services::jabatan_scope::assert_record_access(
        &u,
        created_by,
        cj.as_deref(),
        is_pengurus(&u),
    )?;
    Ok(Json(row))
}

async fn list_tindakan(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, AppError> {
    gate(&s).await?;
    require_lihat(&u)?;
    let owner: Option<(Option<Uuid>,)> =
        sqlx::query_as("SELECT created_by FROM peminjaman WHERE id = $1")
            .bind(id)
            .fetch_optional(&s.db)
            .await?;
    let Some((created_by,)) = owner else {
        return Err(AppError::NotFound);
    };
    let cb = created_by.unwrap_or(Uuid::nil());
    let cj = samara_core::services::jabatan_scope::creator_jabatan(&s.db, cb).await?;
    samara_core::services::jabatan_scope::assert_record_access(
        &u,
        cb,
        cj.as_deref(),
        is_pengurus(&u),
    )?;
    let rows: Vec<Tindakan> = sqlx::query_as(
        r#"SELECT id, dari_status, ke_status, catatan, created_at
           FROM peminjaman_tindakan WHERE peminjaman_id = $1
           ORDER BY created_at DESC LIMIT 50"#,
    )
    .bind(id)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(json!({ "data": rows })))
}

async fn export_csv(
    State(s): State<AppState>,
    u: AuthUser,
    Query(q): Query<ListQuery>,
) -> Result<Response, AppError> {
    gate(&s).await?;
    require_lihat(&u)?;
    let needle = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let status = q.status.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if let Some(st) = status {
        validate_status(st)?;
    }
    let scope = samara_core::services::jabatan_scope::ScopeParams::resolve(&u, is_pengurus(&u));
    let scope_sql = samara_core::services::jabatan_scope::sql_and_created_by_col("p.created_by", 3);
    let (own, oid, unit, jab) = samara_core::services::jabatan_scope::scope_binds(&scope);

    let sql = format!(
        "{SELECT}
         WHERE ($1::text IS NULL
                OR p.peminjam ILIKE '%' || $1 || '%'
                OR COALESCE(p.jabatan,'') ILIKE '%' || $1 || '%'
                OR a.kod ILIKE '%' || $1 || '%'
                OR a.nama ILIKE '%' || $1 || '%')
           AND ($2::text IS NULL OR p.status = $2)
           {scope_sql}
         ORDER BY p.tarikh_pinjam DESC
         LIMIT 5000"
    );
    let rows: Vec<Peminjaman> = sqlx::query_as(&sql)
        .bind(needle)
        .bind(status)
        .bind(own)
        .bind(oid)
        .bind(unit)
        .bind(jab.as_deref())
        .fetch_all(&s.db)
        .await?;

    let mut out = String::from(
        "aset_kod,aset_nama,peminjam,jabatan,tarikh_pinjam,tarikh_jangka_pulang,tarikh_pulang,status,catatan\n",
    );
    for r in &rows {
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{}\n",
            csv_cell(&r.aset_kod),
            csv_cell(&r.aset_nama),
            csv_cell(&r.peminjam),
            csv_cell(r.jabatan.as_deref().unwrap_or("")),
            r.tarikh_pinjam,
            r.tarikh_jangka_pulang
                .map(|d| d.to_string())
                .unwrap_or_default(),
            r.tarikh_pulang.map(|d| d.to_string()).unwrap_or_default(),
            csv_cell(&r.status),
            csv_cell(r.catatan.as_deref().unwrap_or("")),
        ));
    }

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        "text/csv; charset=utf-8".parse().unwrap(),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        "attachment; filename=\"peminjaman.csv\"".parse().unwrap(),
    );
    Ok((headers, out).into_response())
}

async fn aset_tersedia(
    State(s): State<AppState>,
    u: AuthUser,
) -> Result<Json<Vec<AsetRingkas>>, AppError> {
    gate(&s).await?;
    require_lihat(&u)?;
    let rows: Vec<AsetRingkas> = sqlx::query_as(
        r#"SELECT id, kod, nama, status FROM inventori_aset
           WHERE status = 'AKTIF'
             AND id NOT IN (
               SELECT aset_id FROM peminjaman
               WHERE status IN ('TEMPAHAN', 'DILULUSKAN', 'DIPINJAM')
             )
           ORDER BY kod"#,
    )
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

async fn create(
    State(s): State<AppState>,
    me: AuthUser,
    ctx: ClientCtx,
    Json(p): Json<CreatePinjam>,
) -> Result<(StatusCode, Json<Peminjaman>), AppError> {
    gate(&s).await?;
    require_hantar(&me)?;
    let pengurus = is_pengurus(&me);
    // Awam: nama dari profil; tidak boleh pinjam segera.
    let peminjam = if pengurus {
        clean(&p.peminjam)
    } else {
        clean(&me.nama_penuh)
    };
    if peminjam.len() < 2 {
        return Err(AppError::BadRequest("Nama peminjam terlalu pendek.".into()));
    }
    let tarikh = p.tarikh_pinjam.unwrap_or_else(|| Utc::now().date_naive());
    let segera = pengurus && p.segera;
    let status_awal = if segera { "DIPINJAM" } else { "TEMPAHAN" };

    let mut tx = s.db.begin().await?;

    let aset: Option<(Uuid, String)> =
        sqlx::query_as("SELECT id, status FROM inventori_aset WHERE id = $1 FOR UPDATE")
            .bind(p.aset_id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some((_, st)) = aset else {
        return Err(AppError::BadRequest("Aset tidak dijumpai.".into()));
    };
    if st != "AKTIF" {
        return Err(AppError::BadRequest(
            "Aset tidak tersedia untuk dipinjam (status mestilah AKTIF).".into(),
        ));
    }

    let id: Uuid = sqlx::query_scalar(
        r#"INSERT INTO peminjaman
             (aset_id, peminjam, jabatan, tarikh_pinjam, tarikh_jangka_pulang,
              status, catatan, created_by)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
           RETURNING id"#,
    )
    .bind(p.aset_id)
    .bind(&peminjam)
    .bind(
        p.jabatan
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(tarikh)
    .bind(p.tarikh_jangka_pulang)
    .bind(status_awal)
    .bind(
        p.catatan
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(me.id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(ref db) = e {
            let c = db.constraint();
            if c == Some("uq_peminjaman_aset_aktif") || c == Some("uq_peminjaman_aset_tempah") {
                return AppError::BadRequest(
                    "Aset ini sudah ada tempahan atau pinjaman aktif.".into(),
                );
            }
        }
        AppError::from(e)
    })?;

    if status_awal == "DIPINJAM" {
        sqlx::query(
            "UPDATE inventori_aset SET status = 'DIPINJAM', updated_at = NOW() WHERE id = $1",
        )
        .bind(p.aset_id)
        .execute(&mut *tx)
        .await?;
    }

    let catatan_awal = if segera {
        Some("Pinjaman segera (tanpa tempahan)")
    } else {
        Some("Tempahan dihantar")
    };
    log_tindakan(&mut tx, id, me.id, None, status_awal, catatan_awal).await?;
    tx.commit().await?;

    let sql = format!("{SELECT} WHERE p.id = $1");
    let row: Peminjaman = sqlx::query_as(&sql).bind(id).fetch_one(&s.db).await?;

    audit_admin(
        &s,
        &me,
        &ctx,
        "CREATE",
        AUDIT_MOD,
        &format!("peminjaman/{}", row.id),
        &format!(
            "{} {}: {} → {}",
            if segera { "Pinjam" } else { "Tempah" },
            row.aset_kod,
            row.aset_nama,
            row.peminjam
        ),
    )
    .await;

    notify(
        &s,
        if segera {
            format!("Pinjaman segera: {}", row.aset_kod)
        } else {
            format!("Tempahan baharu: {}", row.aset_kod)
        },
        format!("{} — {}", row.peminjam, row.aset_nama),
    )
    .await;
    crate::integrasi::emit_event(
        &s,
        crate::integrasi::events::PEMINJAMAN_CREATED,
        json!({
            "id": row.id, "aset_kod": row.aset_kod, "peminjam": row.peminjam,
            "status": row.status, "segera": segera,
        }),
    );

    Ok((StatusCode::CREATED, Json(row)))
}

async fn update(
    State(s): State<AppState>,
    me: AuthUser,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdatePinjam>,
) -> Result<Json<Peminjaman>, AppError> {
    gate(&s).await?;
    if !boleh_hantar(&me) {
        return Err(AppError::Forbidden);
    }
    let pengurus = is_pengurus(&me);

    let mut tx = s.db.begin().await?;

    let cur: Option<(String, Uuid, Option<Uuid>)> = sqlx::query_as(
        "SELECT status, aset_id, created_by FROM peminjaman WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((cur_status, aset_id, created_by)) = cur else {
        return Err(AppError::NotFound);
    };

    if !pengurus {
        if created_by != Some(me.id) {
            return Err(AppError::Forbidden);
        }
        if cur_status != "TEMPAHAN" {
            return Err(AppError::Forbidden);
        }
        // Awam: hanya batal atau kemaskini medan semasa TEMPAHAN.
        if let Some(ref st) = p.status {
            let st = st.trim();
            if st != "DIBATALKAN" {
                return Err(AppError::Forbidden);
            }
        }
    }

    let new_status = if let Some(ref st) = p.status {
        let st = st.trim();
        validate_status(st)?;
        if !boleh_tukar_status(&cur_status, st) {
            return Err(AppError::BadRequest(format!(
                "Tidak boleh tukar status dari {cur_status} ke {st}."
            )));
        }
        Some(st.to_owned())
    } else {
        None
    };

    if !is_workflow_aktif(&cur_status)
        && (p.peminjam.is_some()
            || p.jabatan.is_some()
            || p.tarikh_jangka_pulang.is_some()
            || p.catatan.is_some())
        && new_status.is_none()
    {
        return Err(AppError::BadRequest(
            "Rekod yang sudah selesai tidak boleh dikemaskini.".into(),
        ));
    }

    let peminjam = p.peminjam.as_deref().map(clean).filter(|s| !s.is_empty());
    if let Some(ref n) = peminjam {
        if n.len() < 2 {
            return Err(AppError::BadRequest("Nama peminjam terlalu pendek.".into()));
        }
    }

    let becoming_dipinjam = new_status.as_deref() == Some("DIPINJAM") && cur_status != "DIPINJAM";
    let releasing = matches!(
        new_status.as_deref(),
        Some("DIPULANGKAN" | "DIBATALKAN" | "DITOLAK")
    ) && cur_status == "DIPINJAM";
    let set_tarikh_pulang = new_status.as_deref() == Some("DIPULANGKAN");

    if becoming_dipinjam {
        let aset: Option<(String,)> =
            sqlx::query_as("SELECT status FROM inventori_aset WHERE id = $1 FOR UPDATE")
                .bind(aset_id)
                .fetch_optional(&mut *tx)
                .await?;
        let Some((st,)) = aset else {
            return Err(AppError::BadRequest("Aset tidak dijumpai.".into()));
        };
        if st != "AKTIF" {
            return Err(AppError::BadRequest(
                "Aset tidak lagi AKTIF — tidak boleh serah pinjaman.".into(),
            ));
        }
    }

    let row_id: Option<Uuid> = sqlx::query_scalar(
        r#"UPDATE peminjaman SET
             peminjam             = COALESCE($2, peminjam),
             jabatan              = COALESCE($3, jabatan),
             tarikh_jangka_pulang = COALESCE($4, tarikh_jangka_pulang),
             status               = COALESCE($5, status),
             catatan              = COALESCE($6, catatan),
             tarikh_pulang        = CASE
                                      WHEN $7::bool THEN CURRENT_DATE
                                      ELSE tarikh_pulang
                                    END,
             updated_at           = NOW()
           WHERE id = $1
           RETURNING id"#,
    )
    .bind(id)
    .bind(peminjam.as_deref())
    .bind(p.jabatan.as_deref().map(str::trim))
    .bind(p.tarikh_jangka_pulang)
    .bind(new_status.as_deref())
    .bind(p.catatan.as_deref().map(str::trim))
    .bind(set_tarikh_pulang)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(ref db) = e {
            let c = db.constraint();
            if c == Some("uq_peminjaman_aset_aktif") || c == Some("uq_peminjaman_aset_tempah") {
                return AppError::BadRequest(
                    "Aset ini sudah ada tempahan atau pinjaman aktif.".into(),
                );
            }
        }
        AppError::from(e)
    })?;

    if row_id.is_none() {
        return Err(AppError::NotFound);
    }

    if becoming_dipinjam {
        sqlx::query(
            "UPDATE inventori_aset SET status = 'DIPINJAM', updated_at = NOW() WHERE id = $1",
        )
        .bind(aset_id)
        .execute(&mut *tx)
        .await?;
    }
    if releasing {
        sqlx::query("UPDATE inventori_aset SET status = 'AKTIF', updated_at = NOW() WHERE id = $1")
            .bind(aset_id)
            .execute(&mut *tx)
            .await?;
    }

    if let Some(ref ke) = new_status {
        if ke.as_str() != cur_status {
            let note = p
                .catatan_tindakan
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());
            log_tindakan(&mut tx, id, me.id, Some(&cur_status), ke, note).await?;
        }
    }
    tx.commit().await?;

    let sql = format!("{SELECT} WHERE p.id = $1");
    let row: Peminjaman = sqlx::query_as(&sql).bind(id).fetch_one(&s.db).await?;

    let action_detail = match row.status.as_str() {
        "DILULUSKAN" => format!("Lulus tempahan {}: {}", row.aset_kod, row.peminjam),
        "DITOLAK" => format!("Tolak tempahan {}: {}", row.aset_kod, row.peminjam),
        "DIPINJAM" if cur_status != "DIPINJAM" => {
            format!("Serah pinjaman {}: {}", row.aset_kod, row.peminjam)
        }
        "DIPULANGKAN" => format!("Pulangkan {}: {}", row.aset_kod, row.peminjam),
        "DIBATALKAN" => format!("Batalkan pinjaman {}: {}", row.aset_kod, row.peminjam),
        _ => format!("Kemaskini pinjaman {}: {}", row.aset_kod, row.peminjam),
    };
    audit_admin(
        &s,
        &me,
        &ctx,
        "UPDATE",
        AUDIT_MOD,
        &format!("peminjaman/{}", row.id),
        &action_detail,
    )
    .await;

    if let Some(ref ke) = new_status {
        if ke.as_str() != cur_status {
            notify(
                &s,
                format!("Peminjaman {ke}: {}", row.aset_kod),
                format!("{} — {}", row.peminjam, row.aset_nama),
            )
            .await;
            crate::integrasi::emit_event(
                &s,
                crate::integrasi::events::PEMINJAMAN_STATUS,
                json!({
                    "id": row.id, "aset_kod": row.aset_kod, "peminjam": row.peminjam,
                    "dari": cur_status, "ke": ke,
                }),
            );
        }
    }

    Ok(Json(row))
}

async fn delete(
    State(s): State<AppState>,
    me: AuthUser,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    gate(&s).await?;
    require_urus(&me)?;
    let prev: Option<(String, String, String)> = sqlx::query_as(
        r#"SELECT a.kod, p.peminjam, p.status
           FROM peminjaman p JOIN inventori_aset a ON a.id = p.aset_id
           WHERE p.id = $1"#,
    )
    .bind(id)
    .fetch_optional(&s.db)
    .await?;
    let Some((kod, peminjam, status)) = prev else {
        return Err(AppError::NotFound);
    };
    if is_workflow_aktif(&status) {
        return Err(AppError::BadRequest(
            "Selesaikan / batalkan / tolak rekod dahulu sebelum padam.".into(),
        ));
    }
    let n = sqlx::query("DELETE FROM peminjaman WHERE id = $1")
        .bind(id)
        .execute(&s.db)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(AppError::NotFound);
    }

    audit_admin(
        &s,
        &me,
        &ctx,
        "DELETE",
        AUDIT_MOD,
        &format!("peminjaman/{id}"),
        &format!("Padam rekod pinjaman {kod} ({peminjam})"),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

const PAGE: &str = include_str!("../templates/peminjaman.html");
