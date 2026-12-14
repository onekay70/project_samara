//! Aduan / permintaan — awam hantar, pegawai urus/kelulusan + lampiran + SSE.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::Html,
    routing::get,
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::FromRow;
use uuid::Uuid;

use samara_core::{
    app::{env_flag, html_page},
    error::AppError,
    middleware::{audit_admin, AuthUser, ClientCtx, PageUser},
    services::modules,
    services::notifications as notif_svc,
    services::validation::validate_public_url_opt,
    state::AppState,
};

fn allow_http_local() -> bool {
    !env_flag("SESSION_SECURE")
}

pub const KOD: &str = "aduan";

pub mod perms {
    pub const LIHAT: &str = "aduan.lihat";
    pub const URUS: &str = "aduan.urus";
    pub const HANTAR: &str = "aduan.hantar";
}

const KATEGORI: &[&str] = &["ASET", "PERKHIDMATAN", "LAIN"];
const STATUSES: &[&str] = &["BARU", "SEDANG_DIPROSES", "SELESAI", "DITOLAK"];
const AUDIT_MOD: &str = "ADUAN";

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Rekod {
    pub id: Uuid,
    pub tajuk: String,
    pub perihal: String,
    pub kategori: String,
    pub status: String,
    pub balasan: Option<String>,
    pub lampiran_nama: Option<String>,
    pub lampiran_url: Option<String>,
    pub created_by: Uuid,
    pub diurus_oleh: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Tindakan {
    pub id: Uuid,
    pub aduan_id: Uuid,
    pub oleh: Option<Uuid>,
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
pub struct CreateBody {
    pub tajuk: String,
    pub perihal: String,
    pub kategori: Option<String>,
    pub lampiran_nama: Option<String>,
    pub lampiran_url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateBody {
    pub tajuk: Option<String>,
    pub perihal: Option<String>,
    pub kategori: Option<String>,
    pub status: Option<String>,
    pub balasan: Option<String>,
    pub lampiran_nama: Option<String>,
    pub lampiran_url: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/aduan", get(page))
        .route("/api/aduan", get(list).post(create))
        .route("/api/aduan/:id", get(get_one).patch(update).delete(delete))
        .route("/api/aduan/:id/tindakan", get(list_tindakan))
}

fn clean(s: &str) -> String {
    s.trim().to_owned()
}
fn validate_kategori(s: &str) -> Result<(), AppError> {
    if KATEGORI.contains(&s) {
        Ok(())
    } else {
        Err(AppError::BadRequest("Kategori tidak sah.".into()))
    }
}
fn validate_status(s: &str) -> Result<(), AppError> {
    if STATUSES.contains(&s) {
        Ok(())
    } else {
        Err(AppError::BadRequest("Status tidak sah.".into()))
    }
}

/// Aliran kelulusan ringkas.
fn boleh_tukar_status(dari: &str, ke: &str) -> bool {
    if dari == ke {
        return true;
    }
    matches!(
        (dari, ke),
        ("BARU", "SEDANG_DIPROSES")
            | ("BARU", "DITOLAK")
            | ("SEDANG_DIPROSES", "SELESAI")
            | ("SEDANG_DIPROSES", "DITOLAK")
            | ("SEDANG_DIPROSES", "BARU")
            | ("SELESAI", "SEDANG_DIPROSES")
            | ("DITOLAK", "SEDANG_DIPROSES")
            | ("DITOLAK", "BARU")
    )
}

async fn gate(s: &AppState) -> Result<(), AppError> {
    modules::ensure_enabled(s, KOD).await
}
fn boleh_baca(u: &AuthUser) -> bool {
    u.can(perms::LIHAT) || u.can(perms::URUS) || u.can(perms::HANTAR) || u.is_super()
}
fn is_pengurus(u: &AuthUser) -> bool {
    u.can(perms::URUS) || u.is_super()
}

const SELECT: &str = r#"
    SELECT id, tajuk, perihal, kategori, status, balasan,
           lampiran_nama, lampiran_url, created_by, diurus_oleh, created_at, updated_at
    FROM aduan
"#;

async fn page(State(s): State<AppState>, PageUser(_): PageUser) -> Result<Html<String>, AppError> {
    gate(&s).await?;
    Ok(html_page(PAGE, &s.app_name))
}

async fn notify(s: &AppState, title: String, body: String) {
    let _ = notif_svc::emit_domain_alert(s, title, body).await;
}

async fn log_tindakan(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    aduan_id: Uuid,
    oleh: Uuid,
    dari: Option<&str>,
    ke: &str,
    catatan: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"INSERT INTO aduan_tindakan (aduan_id, oleh, dari_status, ke_status, catatan)
           VALUES ($1,$2,$3,$4,$5)"#,
    )
    .bind(aduan_id)
    .bind(oleh)
    .bind(dari)
    .bind(ke)
    .bind(catatan)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn list(
    State(s): State<AppState>,
    u: AuthUser,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, AppError> {
    gate(&s).await?;
    if !boleh_baca(&u) {
        return Err(AppError::Forbidden);
    }
    let page = q.page.max(1);
    let pp = q.per_page.clamp(1, 50);
    let offset = (page - 1) * pp;
    let needle = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let status = q.status.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if let Some(st) = status {
        validate_status(st)?;
    }
    let scope = samara_core::services::jabatan_scope::ScopeParams::resolve(&u, is_pengurus(&u));
    let scope_sql = samara_core::services::jabatan_scope::sql_and_created_by(3);
    let (own, oid, unit, jab) = samara_core::services::jabatan_scope::scope_binds(&scope);

    let (total,): (i64,) = sqlx::query_as(&format!(
        "SELECT COUNT(*) FROM aduan
           WHERE ($1::text IS NULL OR tajuk ILIKE '%'||$1||'%' OR perihal ILIKE '%'||$1||'%')
             AND ($2::text IS NULL OR status = $2)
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

    let rows: Vec<Rekod> = sqlx::query_as(&format!(
        "{SELECT}
         WHERE ($1::text IS NULL OR tajuk ILIKE '%'||$1||'%' OR perihal ILIKE '%'||$1||'%')
           AND ($2::text IS NULL OR status = $2)
           {scope_sql}
         ORDER BY created_at DESC LIMIT $7 OFFSET $8"
    ))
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
        "data": rows, "page": page, "per_page": pp, "total": total, "total_pages": pages.max(1),
        "boleh_urus": is_pengurus(&u),
        "boleh_hantar": u.can(perms::HANTAR) || is_pengurus(&u),
        "saya_id": u.id,
    })))
}

async fn get_one(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Rekod>, AppError> {
    gate(&s).await?;
    if !boleh_baca(&u) {
        return Err(AppError::Forbidden);
    }
    let row: Option<Rekod> = sqlx::query_as(&format!("{SELECT} WHERE id = $1"))
        .bind(id)
        .fetch_optional(&s.db)
        .await?;
    let row = row.ok_or(AppError::NotFound)?;
    let cj = samara_core::services::jabatan_scope::creator_jabatan(&s.db, row.created_by).await?;
    samara_core::services::jabatan_scope::assert_record_access(
        &u,
        row.created_by,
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
    if !boleh_baca(&u) {
        return Err(AppError::Forbidden);
    }
    let owner: Option<(Uuid,)> = sqlx::query_as("SELECT created_by FROM aduan WHERE id = $1")
        .bind(id)
        .fetch_optional(&s.db)
        .await?;
    let Some((created_by,)) = owner else {
        return Err(AppError::NotFound);
    };
    let cj = samara_core::services::jabatan_scope::creator_jabatan(&s.db, created_by).await?;
    samara_core::services::jabatan_scope::assert_record_access(
        &u,
        created_by,
        cj.as_deref(),
        is_pengurus(&u),
    )?;

    let rows: Vec<Tindakan> = sqlx::query_as(
        r#"SELECT id, aduan_id, oleh, dari_status, ke_status, catatan, created_at
           FROM aduan_tindakan WHERE aduan_id = $1 ORDER BY created_at DESC LIMIT 50"#,
    )
    .bind(id)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(json!({ "data": rows })))
}

async fn create(
    State(s): State<AppState>,
    me: AuthUser,
    ctx: ClientCtx,
    Json(p): Json<CreateBody>,
) -> Result<(StatusCode, Json<Rekod>), AppError> {
    gate(&s).await?;
    if !(me.can(perms::HANTAR) || me.can(perms::URUS) || me.is_super()) {
        return Err(AppError::Forbidden);
    }
    let tajuk = clean(&p.tajuk);
    let perihal = clean(&p.perihal);
    if tajuk.len() < 2 || perihal.len() < 2 {
        return Err(AppError::BadRequest("Tajuk dan perihal wajib.".into()));
    }
    let kategori = p
        .kategori
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("LAIN");
    validate_kategori(kategori)?;
    let lampiran_nama = p
        .lampiran_nama
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let lampiran_url = validate_public_url_opt(p.lampiran_url.as_deref(), allow_http_local())?;

    let mut tx = s.db.begin().await?;
    let row: Rekod = sqlx::query_as(
        r#"INSERT INTO aduan (tajuk, perihal, kategori, status, lampiran_nama, lampiran_url, created_by)
           VALUES ($1,$2,$3,'BARU',$4,$5,$6)
           RETURNING id, tajuk, perihal, kategori, status, balasan,
                     lampiran_nama, lampiran_url, created_by, diurus_oleh, created_at, updated_at"#,
    )
    .bind(&tajuk).bind(&perihal).bind(kategori)
    .bind(lampiran_nama).bind(lampiran_url.as_deref()).bind(me.id)
    .fetch_one(&mut *tx).await?;

    log_tindakan(&mut tx, row.id, me.id, None, "BARU", Some("Aduan dihantar")).await?;
    tx.commit().await?;
    audit_admin(
        &s,
        &me,
        &ctx,
        "CREATE",
        AUDIT_MOD,
        &format!("aduan/{}", row.id),
        &format!("Aduan baharu: {}", row.tajuk),
    )
    .await;
    notify(
        &s,
        "Aduan baharu".into(),
        format!("{} · {} ({})", row.tajuk, row.kategori, me.nama_penuh),
    )
    .await;
    crate::integrasi::emit_event(
        &s,
        crate::integrasi::events::ADUAN_CREATED,
        json!({
            "id": row.id, "tajuk": row.tajuk, "kategori": row.kategori,
            "status": row.status, "oleh": me.nama_penuh,
        }),
    );
    Ok((StatusCode::CREATED, Json(row)))
}

async fn update(
    State(s): State<AppState>,
    me: AuthUser,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdateBody>,
) -> Result<Json<Rekod>, AppError> {
    gate(&s).await?;
    let mut tx = s.db.begin().await?;
    let cur: Option<Rekod> = sqlx::query_as(&format!("{SELECT} WHERE id = $1 FOR UPDATE"))
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    let cur = cur.ok_or(AppError::NotFound)?;

    if is_pengurus(&me) {
        if let Some(ref st) = p.status {
            let ke = st.trim();
            validate_status(ke)?;
            if !boleh_tukar_status(&cur.status, ke) {
                return Err(AppError::BadRequest(format!(
                    "Tidak boleh tukar status {} → {}.",
                    cur.status, ke
                )));
            }
        }
        if let Some(ref k) = p.kategori {
            validate_kategori(k.trim())?;
        }
        let tajuk = p.tajuk.as_deref().map(clean).filter(|s| !s.is_empty());
        let perihal = p.perihal.as_deref().map(clean).filter(|s| !s.is_empty());
        let new_status = p.status.as_deref().map(str::trim);
        let status_changed = new_status
            .map(|st| st != cur.status.as_str())
            .unwrap_or(false);
        let lampiran_url = validate_public_url_opt(p.lampiran_url.as_deref(), allow_http_local())?;

        let row: Rekod = sqlx::query_as(
            r#"UPDATE aduan SET
                 tajuk = COALESCE($2, tajuk),
                 perihal = COALESCE($3, perihal),
                 kategori = COALESCE($4, kategori),
                 status = COALESCE($5, status),
                 balasan = COALESCE($6, balasan),
                 lampiran_nama = COALESCE($7, lampiran_nama),
                 lampiran_url = COALESCE($8, lampiran_url),
                 diurus_oleh = $9,
                 updated_at = NOW()
               WHERE id = $1
               RETURNING id, tajuk, perihal, kategori, status, balasan,
                         lampiran_nama, lampiran_url, created_by, diurus_oleh, created_at, updated_at"#,
        )
        .bind(id).bind(tajuk.as_deref()).bind(perihal.as_deref())
        .bind(p.kategori.as_deref().map(str::trim))
        .bind(new_status)
        .bind(p.balasan.as_deref().map(str::trim))
        .bind(p.lampiran_nama.as_deref().map(str::trim))
        .bind(lampiran_url.as_deref())
        .bind(me.id)
        .fetch_one(&mut *tx).await?;

        if status_changed {
            log_tindakan(
                &mut tx,
                row.id,
                me.id,
                Some(&cur.status),
                &row.status,
                p.balasan
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty()),
            )
            .await?;
        }
        tx.commit().await?;
        if status_changed {
            notify(
                &s,
                format!("Aduan → {}", row.status),
                format!("{} dikemas kini oleh {}", row.tajuk, me.nama_penuh),
            )
            .await;
            crate::integrasi::emit_event(
                &s,
                crate::integrasi::events::ADUAN_STATUS,
                json!({
                    "id": row.id, "tajuk": row.tajuk,
                    "dari": cur.status, "ke": row.status, "oleh": me.nama_penuh,
                }),
            );
        }
        audit_admin(
            &s,
            &me,
            &ctx,
            "UPDATE",
            AUDIT_MOD,
            &format!("aduan/{id}"),
            &format!("Urus aduan: {} ({})", row.tajuk, row.status),
        )
        .await;
        return Ok(Json(row));
    }

    if cur.created_by != me.id || cur.status != "BARU" {
        return Err(AppError::Forbidden);
    }
    if !me.can(perms::HANTAR) {
        return Err(AppError::Forbidden);
    }
    // Awam tidak boleh ubah status/balasan walaupun dihantar dalam payload
    if p.status.is_some() || p.balasan.is_some() {
        return Err(AppError::Forbidden);
    }
    let tajuk = p.tajuk.as_deref().map(clean).filter(|s| !s.is_empty());
    let perihal = p.perihal.as_deref().map(clean).filter(|s| !s.is_empty());
    if let Some(ref k) = p.kategori {
        validate_kategori(k.trim())?;
    }
    let lampiran_url = validate_public_url_opt(p.lampiran_url.as_deref(), allow_http_local())?;
    let row: Rekod = sqlx::query_as(
        r#"UPDATE aduan SET
             tajuk = COALESCE($2, tajuk),
             perihal = COALESCE($3, perihal),
             kategori = COALESCE($4, kategori),
             lampiran_nama = COALESCE($5, lampiran_nama),
             lampiran_url = COALESCE($6, lampiran_url),
             updated_at = NOW()
           WHERE id = $1
           RETURNING id, tajuk, perihal, kategori, status, balasan,
                     lampiran_nama, lampiran_url, created_by, diurus_oleh, created_at, updated_at"#,
    )
    .bind(id)
    .bind(tajuk.as_deref())
    .bind(perihal.as_deref())
    .bind(p.kategori.as_deref().map(str::trim))
    .bind(p.lampiran_nama.as_deref().map(str::trim))
    .bind(lampiran_url.as_deref())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    audit_admin(
        &s,
        &me,
        &ctx,
        "UPDATE",
        AUDIT_MOD,
        &format!("aduan/{id}"),
        &format!("Kemaskini aduan sendiri: {}", row.tajuk),
    )
    .await;
    Ok(Json(row))
}

async fn delete(
    State(s): State<AppState>,
    me: AuthUser,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    gate(&s).await?;
    let cur: Option<(Uuid, String, String)> =
        sqlx::query_as("SELECT created_by, tajuk, status FROM aduan WHERE id = $1")
            .bind(id)
            .fetch_optional(&s.db)
            .await?;
    let Some((owner, tajuk, status)) = cur else {
        return Err(AppError::NotFound);
    };

    if is_pengurus(&me) {
        sqlx::query("DELETE FROM aduan WHERE id = $1")
            .bind(id)
            .execute(&s.db)
            .await?;
        audit_admin(
            &s,
            &me,
            &ctx,
            "DELETE",
            AUDIT_MOD,
            &format!("aduan/{id}"),
            &format!("Padam aduan: {tajuk}"),
        )
        .await;
        return Ok(StatusCode::NO_CONTENT);
    }
    if !me.can(perms::HANTAR) || owner != me.id || status != "BARU" {
        return Err(AppError::Forbidden);
    }
    sqlx::query("DELETE FROM aduan WHERE id = $1")
        .bind(id)
        .execute(&s.db)
        .await?;
    audit_admin(
        &s,
        &me,
        &ctx,
        "DELETE",
        AUDIT_MOD,
        &format!("aduan/{id}"),
        &format!("Batalkan aduan: {tajuk}"),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

const PAGE: &str = include_str!("../templates/aduan.html");
