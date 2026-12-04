//! Daftar insiden keselamatan / PDPA (Super Admin).

use axum::{
    extract::{Path, Query, State},
    response::Html,
    Json,
};
use chrono::{Duration, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    app::html_page,
    error::AppError,
    middleware::{audit_admin, ClientCtx, SuperAdmin, SuperAdminPage},
    models::notif_kinds,
    services::{log_audit, notifications},
    state::AppState,
};

const PAGE: &str = include_str!("../../templates/incidents.html");
/// Sasaran pemakluman PDP (jam) — rujuk docs/INCIDENT_RESPONSE.md; bukan undang-undang keras.
const PDP_TARGET_HOURS: i64 = 72;

/// GET /admin/insiden
pub async fn page(State(s): State<AppState>, SuperAdminPage(_): SuperAdminPage) -> Html<String> {
    html_page(PAGE, &s.app_name)
}

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    #[serde(default)]
    pub status: Option<String>,
}

async fn next_kod(db: &sqlx::PgPool) -> Result<String, AppError> {
    let year = Utc::now().format("%Y");
    let n: i64 = sqlx::query_scalar(
        r#"SELECT COUNT(*) + 1 FROM security_incidents
           WHERE kod LIKE $1"#,
    )
    .bind(format!("INS-{year}-%"))
    .fetch_one(db)
    .await?;
    Ok(format!("INS-{year}-{n:04}"))
}

fn deadline_json(dikesan: chrono::DateTime<Utc>, pdp: Option<chrono::DateTime<Utc>>) -> Value {
    let due = dikesan + Duration::hours(PDP_TARGET_HOURS);
    json!({
        "pdp_target_hours": PDP_TARGET_HOURS,
        "pdp_due_at": due,
        "pdp_dimaklum": pdp.is_some(),
        "pdp_overdue": pdp.is_none() && Utc::now() > due,
    })
}

/// GET /api/admin/incidents
pub async fn list(
    State(s): State<AppState>,
    SuperAdmin(_): SuperAdmin,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, AppError> {
    let status = q
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "all");

    let rows: Vec<(
        Uuid,
        String,
        String,
        String,
        String,
        String,
        chrono::DateTime<Utc>,
        Option<String>,
        Option<i32>,
        Option<chrono::DateTime<Utc>>,
        Option<chrono::DateTime<Utc>>,
    )> = if let Some(st) = status {
        sqlx::query_as(
            r#"SELECT i.id, i.kod, i.tajuk, i.kategori, i.tahap, i.status, i.dikesan_pada,
                      u.emel, i.bilangan_subjek, i.pdp_dimaklum_pada, i.subjek_dimaklum_pada
               FROM security_incidents i
               LEFT JOIN users u ON u.id = i.dilapor_oleh
               WHERE i.status = $1
               ORDER BY i.dikesan_pada DESC
               LIMIT 100"#,
        )
        .bind(st)
        .fetch_all(&s.db)
        .await?
    } else {
        sqlx::query_as(
            r#"SELECT i.id, i.kod, i.tajuk, i.kategori, i.tahap, i.status, i.dikesan_pada,
                      u.emel, i.bilangan_subjek, i.pdp_dimaklum_pada, i.subjek_dimaklum_pada
               FROM security_incidents i
               LEFT JOIN users u ON u.id = i.dilapor_oleh
               ORDER BY i.dikesan_pada DESC
               LIMIT 100"#,
        )
        .fetch_all(&s.db)
        .await?
    };

    let items: Vec<Value> = rows
        .into_iter()
        .map(
            |(id, kod, tajuk, kategori, tahap, status, dikesan, emel, bil, pdp, subjek)| {
                let mut o = json!({
                    "id": id,
                    "kod": kod,
                    "tajuk": tajuk,
                    "kategori": kategori,
                    "tahap": tahap,
                    "status": status,
                    "dikesan_pada": dikesan,
                    "dilapor_oleh_emel": emel,
                    "bilangan_subjek": bil,
                    "pdp_dimaklum_pada": pdp,
                    "subjek_dimaklum_pada": subjek,
                });
                if let Some(obj) = o.as_object_mut() {
                    obj.insert("deadline".into(), deadline_json(dikesan, pdp));
                }
                o
            },
        )
        .collect();

    Ok(Json(json!({ "items": items, "pdp_target_hours": PDP_TARGET_HOURS })))
}

#[derive(Debug, Deserialize)]
pub struct CreateBody {
    pub tajuk: String,
    #[serde(default)]
    pub keterangan: String,
    pub kategori: String,
    #[serde(default = "default_tahap")]
    pub tahap: String,
    #[serde(default)]
    pub data_terjejas: Option<String>,
    #[serde(default)]
    pub bilangan_subjek: Option<i32>,
}

fn default_tahap() -> String {
    "SEDERHANA".into()
}

/// POST /api/admin/incidents
pub async fn create(
    State(s): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Json(body): Json<CreateBody>,
) -> Result<Json<Value>, AppError> {
    let tajuk = body.tajuk.trim();
    if tajuk.is_empty() {
        return Err(AppError::BadRequest("tajuk wajib".into()));
    }
    let kat = body.kategori.trim().to_ascii_uppercase();
    if !matches!(
        kat.as_str(),
        "PDPA_BREACH" | "AKSES_TIDAK_SAH" | "HILANG_DATA" | "LAIN"
    ) {
        return Err(AppError::BadRequest(
            "kategori: PDPA_BREACH|AKSES_TIDAK_SAH|HILANG_DATA|LAIN".into(),
        ));
    }
    let tahap = body.tahap.trim().to_ascii_uppercase();
    if !matches!(tahap.as_str(), "RENDAH" | "SEDERHANA" | "TINGGI" | "KRITIKAL") {
        return Err(AppError::BadRequest(
            "tahap: RENDAH|SEDERHANA|TINGGI|KRITIKAL".into(),
        ));
    }

    let kod = next_kod(&s.db).await?;
    let (id, dikesan): (Uuid, chrono::DateTime<Utc>) = sqlx::query_as(
        r#"INSERT INTO security_incidents
             (kod, tajuk, keterangan, kategori, tahap, dilapor_oleh, data_terjejas, bilangan_subjek)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
           RETURNING id, dikesan_pada"#,
    )
    .bind(&kod)
    .bind(tajuk)
    .bind(body.keterangan.trim())
    .bind(&kat)
    .bind(&tahap)
    .bind(me.id)
    .bind(body.data_terjejas.as_deref())
    .bind(body.bilangan_subjek)
    .fetch_one(&s.db)
    .await?;

    let _ = sqlx::query(
        r#"INSERT INTO security_incident_events (incident_id, oleh, nota, status_baru)
           VALUES ($1, $2, $3, 'DILAPOR')"#,
    )
    .bind(id)
    .bind(me.id)
    .bind("Insiden didaftarkan")
    .execute(&s.db)
    .await;

    audit_admin(
        &s,
        &me,
        &ctx,
        "CREATE",
        "SYSTEM",
        &format!("incident/{kod}"),
        tajuk,
    )
    .await;

    if let Ok(ids) = notifications::admin_recipient_ids(&s.db).await {
        let _ = notifications::emit_to_users(
            &s,
            notif_kinds::INCIDENT,
            &format!("Insiden {kod}"),
            &format!("{tahap} · {kat} — {tajuk}"),
            &ids,
        )
        .await;
    }

    Ok(Json(json!({
        "id": id,
        "kod": kod,
        "deadline": deadline_json(dikesan, None),
    })))
}

#[derive(Debug, Deserialize)]
pub struct UpdateBody {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub tahap: Option<String>,
    #[serde(default)]
    pub keterangan: Option<String>,
    #[serde(default)]
    pub data_terjejas: Option<String>,
    #[serde(default)]
    pub bilangan_subjek: Option<i32>,
    #[serde(default)]
    pub tindakan_pembetulan: Option<String>,
    #[serde(default)]
    pub nota: Option<String>,
    /// Tanda masa pemakluman Pesuruhjaya (PDP) — ISO atau "now".
    #[serde(default)]
    pub pdp_dimaklum: Option<String>,
    #[serde(default)]
    pub subjek_dimaklum: Option<String>,
}

fn parse_now_or_ts(v: Option<&str>) -> Option<chrono::DateTime<Utc>> {
    let s = v?.trim();
    if s.is_empty() {
        return None;
    }
    if s.eq_ignore_ascii_case("now") {
        return Some(Utc::now());
    }
    chrono::DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|d| d.with_timezone(&Utc))
}

/// PATCH /api/admin/incidents/:id
pub async fn update(
    State(s): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateBody>,
) -> Result<Json<Value>, AppError> {
    let exists: Option<(String, String)> =
        sqlx::query_as("SELECT kod, status FROM security_incidents WHERE id = $1")
            .bind(id)
            .fetch_optional(&s.db)
            .await?;
    let (kod, old_status) = exists.ok_or(AppError::NotFound)?;

    let status = body
        .status
        .as_deref()
        .map(str::trim)
        .map(|s| s.to_ascii_uppercase())
        .filter(|s| !s.is_empty());
    if let Some(ref st) = status {
        if !matches!(
            st.as_str(),
            "DILAPOR" | "SIASATAN" | "DIKONTAIN" | "DIPERAKU" | "DITUTUP"
        ) {
            return Err(AppError::BadRequest("status tidak sah".into()));
        }
    }

    let pdp = parse_now_or_ts(body.pdp_dimaklum.as_deref());
    let subjek = parse_now_or_ts(body.subjek_dimaklum.as_deref());

    sqlx::query(
        r#"UPDATE security_incidents SET
             status = COALESCE($2, status),
             tahap = COALESCE($3, tahap),
             keterangan = COALESCE($4, keterangan),
             data_terjejas = COALESCE($5, data_terjejas),
             bilangan_subjek = COALESCE($6, bilangan_subjek),
             tindakan_pembetulan = COALESCE($7, tindakan_pembetulan),
             pdp_dimaklum_pada = COALESCE($8, pdp_dimaklum_pada),
             subjek_dimaklum_pada = COALESCE($9, subjek_dimaklum_pada),
             updated_at = NOW()
           WHERE id = $1"#,
    )
    .bind(id)
    .bind(status.as_deref())
    .bind(
        body.tahap
            .as_deref()
            .map(str::trim)
            .map(|s| s.to_ascii_uppercase())
            .filter(|s| !s.is_empty()),
    )
    .bind(body.keterangan.as_deref())
    .bind(body.data_terjejas.as_deref())
    .bind(body.bilangan_subjek)
    .bind(body.tindakan_pembetulan.as_deref())
    .bind(pdp)
    .bind(subjek)
    .execute(&s.db)
    .await?;

    let nota = body
        .nota
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Kemaskini insiden");
    let status_baru = status.as_deref().unwrap_or(&old_status);
    let _ = sqlx::query(
        r#"INSERT INTO security_incident_events (incident_id, oleh, nota, status_baru)
           VALUES ($1, $2, $3, $4)"#,
    )
    .bind(id)
    .bind(me.id)
    .bind(nota)
    .bind(status_baru)
    .execute(&s.db)
    .await;

    log_audit(
        &s.db,
        Some(me.id),
        Some(&me.nama_penuh),
        "UPDATE",
        "SYSTEM",
        Some(&format!("incident/{kod}")),
        Some(nota),
        Some(&ctx.ip),
        ctx.ua.as_deref(),
    )
    .await;

    Ok(Json(json!({ "status": "ok", "kod": kod })))
}

/// GET /api/admin/incidents/:id
pub async fn get_one(
    State(s): State<AppState>,
    SuperAdmin(_): SuperAdmin,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, AppError> {
    let row: Option<(
        Uuid,
        String,
        String,
        String,
        String,
        String,
        String,
        chrono::DateTime<Utc>,
        Option<String>,
        Option<i32>,
        Option<chrono::DateTime<Utc>>,
        Option<chrono::DateTime<Utc>>,
        Option<String>,
        Option<String>,
    )> = sqlx::query_as(
        r#"SELECT i.id, i.kod, i.tajuk, i.keterangan, i.kategori, i.tahap, i.status,
                  i.dikesan_pada, i.data_terjejas, i.bilangan_subjek,
                  i.pdp_dimaklum_pada, i.subjek_dimaklum_pada, i.tindakan_pembetulan, u.emel
           FROM security_incidents i
           LEFT JOIN users u ON u.id = i.dilapor_oleh
           WHERE i.id = $1"#,
    )
    .bind(id)
    .fetch_optional(&s.db)
    .await?;

    let (
        id,
        kod,
        tajuk,
        keterangan,
        kategori,
        tahap,
        status,
        dikesan,
        data_terjejas,
        bil,
        pdp,
        subjek,
        tindakan,
        emel,
    ) = row.ok_or(AppError::NotFound)?;

    let events: Vec<(Uuid, Option<String>, String, Option<String>, chrono::DateTime<Utc>)> =
        sqlx::query_as(
            r#"SELECT e.id, u.emel, e.nota, e.status_baru, e.created_at
               FROM security_incident_events e
               LEFT JOIN users u ON u.id = e.oleh
               WHERE e.incident_id = $1
               ORDER BY e.created_at"#,
        )
        .bind(id)
        .fetch_all(&s.db)
        .await?;

    Ok(Json(json!({
        "id": id,
        "kod": kod,
        "tajuk": tajuk,
        "keterangan": keterangan,
        "kategori": kategori,
        "tahap": tahap,
        "status": status,
        "dikesan_pada": dikesan,
        "data_terjejas": data_terjejas,
        "bilangan_subjek": bil,
        "pdp_dimaklum_pada": pdp,
        "subjek_dimaklum_pada": subjek,
        "tindakan_pembetulan": tindakan,
        "dilapor_oleh_emel": emel,
        "deadline": deadline_json(dikesan, pdp),
        "events": events.into_iter().map(|(eid, eemel, nota, st, at)| json!({
            "id": eid, "oleh_emel": eemel, "nota": nota, "status_baru": st, "created_at": at
        })).collect::<Vec<_>>(),
    })))
}
