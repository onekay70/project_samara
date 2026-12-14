use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{Html, Redirect},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    app::html_page,
    error::AppError,
    middleware::{audit_admin, ClientCtx, SuperAdmin, SuperAdminPage},
    models::{BandarItem, DaerahItem, LookupItem, LookupPayload, MukimItem, Paged, PoskodItem},
    state::AppState,
};

// =====================================================================
//  PAGINATION
// =====================================================================
fn d_page() -> i64 {
    1
}
fn d_pp() -> i64 {
    5
}
const MAX_PP: i64 = 50;

#[derive(Debug, Deserialize)]
pub struct LookupListQuery {
    #[serde(default = "d_page")]
    pub page: i64,
    #[serde(default = "d_pp")]
    pub per_page: i64,
    pub q: Option<String>,
    pub parent: Option<String>, // untuk filter by parent kod
}

// =====================================================================
//  HALAMAN
// =====================================================================
pub async fn page_root() -> Redirect {
    Redirect::to("/admin/lookup/negeri")
}

pub async fn page(
    State(s): State<AppState>,
    SuperAdminPage(_): SuperAdminPage,
    Path(jenis): Path<String>,
) -> Result<Html<String>, AppError> {
    match jenis.as_str() {
        "negeri" | "bandar" | "daerah" | "mukim" | "poskod" => Ok(html_page(
            include_str!("../../templates/lookup.html"),
            &s.app_name,
        )),
        _ => Err(AppError::NotFound),
    }
}

// =====================================================================
//  PUBLIC CASCADING
// =====================================================================
pub async fn public_negeri(
    State(state): State<AppState>,
) -> Result<Json<Vec<LookupItem>>, AppError> {
    Ok(Json(
        sqlx::query_as(
            "SELECT kod, nama, is_active FROM ref_negeri WHERE is_active = TRUE ORDER BY nama",
        )
        .fetch_all(&state.db)
        .await?,
    ))
}

pub async fn public_bandar(
    State(state): State<AppState>,
    Path(negeri_kod): Path<String>,
) -> Result<Json<Vec<BandarItem>>, AppError> {
    Ok(Json(
        sqlx::query_as(
            "SELECT kod, negeri_kod, nama, is_active FROM ref_bandar
         WHERE negeri_kod = $1 AND is_active = TRUE ORDER BY nama",
        )
        .bind(&negeri_kod)
        .fetch_all(&state.db)
        .await?,
    ))
}

pub async fn public_daerah(
    State(state): State<AppState>,
    Path(bandar_kod): Path<String>,
) -> Result<Json<Vec<DaerahItem>>, AppError> {
    Ok(Json(
        sqlx::query_as(
            "SELECT kod, bandar_kod, nama, is_active FROM ref_daerah
         WHERE bandar_kod = $1 AND is_active = TRUE ORDER BY nama",
        )
        .bind(&bandar_kod)
        .fetch_all(&state.db)
        .await?,
    ))
}

pub async fn public_mukim(
    State(state): State<AppState>,
    Path(daerah_kod): Path<String>,
) -> Result<Json<Vec<MukimItem>>, AppError> {
    Ok(Json(
        sqlx::query_as(
            "SELECT kod, daerah_kod, nama, is_active FROM ref_mukim
         WHERE daerah_kod = $1 AND is_active = TRUE ORDER BY nama",
        )
        .bind(&daerah_kod)
        .fetch_all(&state.db)
        .await?,
    ))
}

pub async fn public_poskod(
    State(state): State<AppState>,
    Path(bandar_kod): Path<String>,
) -> Result<Json<Vec<PoskodItem>>, AppError> {
    Ok(Json(
        sqlx::query_as(
            "SELECT kod, bandar_kod, poskod, is_active FROM ref_poskod
         WHERE bandar_kod = $1 AND is_active = TRUE ORDER BY poskod",
        )
        .bind(&bandar_kod)
        .fetch_all(&state.db)
        .await?,
    ))
}

// =====================================================================
//  ADMIN LIST (paginated) — satu fungsi generik untuk semua jenis
// =====================================================================

/// Senarai berhalaman bagi jadual rujukan.
/// `table`, `cols`, `parent_col` & `search_col` ialah nilai STATIK daripada
/// kod (bukan input pengguna), jadi selamat untuk digabung ke dalam SQL.
async fn admin_list<T>(
    db: &sqlx::PgPool,
    q: &LookupListQuery,
    table: &str,
    cols: &str,
    parent_col: Option<&str>,
    search_col: &str,
) -> Result<Json<Paged<T>>, AppError>
where
    T: for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow> + Send + Unpin + serde::Serialize,
{
    let page = q.page.max(1);
    let pp = q.per_page.clamp(1, MAX_PP);
    let off = (page - 1) * pp;
    let srch = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let par = q.parent.as_deref().filter(|s| !s.is_empty());

    let parent_clause = match parent_col {
        Some(c) => format!("AND ($2::text IS NULL OR {c} = $2)"),
        None => "AND ($2::text IS NULL OR TRUE)".to_string(),
    };
    let where_sql = format!(
        "WHERE ($1::text IS NULL OR {search_col} ILIKE '%'||$1||'%' OR kod ILIKE '%'||$1||'%') {parent_clause}"
    );

    let (total,): (i64,) = sqlx::query_as(&format!("SELECT COUNT(*) FROM {table} {where_sql}"))
        .bind(srch)
        .bind(par)
        .fetch_one(db)
        .await?;

    let data: Vec<T> = sqlx::query_as(&format!(
        "SELECT {cols} FROM {table} {where_sql} ORDER BY {search_col} LIMIT $3 OFFSET $4"
    ))
    .bind(srch)
    .bind(par)
    .bind(pp)
    .bind(off)
    .fetch_all(db)
    .await?;

    Ok(Json(Paged {
        data,
        total,
        page,
        per_page: pp,
        total_pages: ((total as f64) / (pp as f64)).ceil() as i64,
    }))
}

pub async fn admin_list_negeri(
    State(state): State<AppState>,
    SuperAdmin(_): SuperAdmin,
    Query(q): Query<LookupListQuery>,
) -> Result<Json<Paged<LookupItem>>, AppError> {
    admin_list(
        &state.db,
        &q,
        "ref_negeri",
        "kod, nama, is_active",
        None,
        "nama",
    )
    .await
}

pub async fn admin_list_bandar(
    State(state): State<AppState>,
    SuperAdmin(_): SuperAdmin,
    Query(q): Query<LookupListQuery>,
) -> Result<Json<Paged<BandarItem>>, AppError> {
    admin_list(
        &state.db,
        &q,
        "ref_bandar",
        "kod, negeri_kod, nama, is_active",
        Some("negeri_kod"),
        "nama",
    )
    .await
}

pub async fn admin_list_daerah(
    State(state): State<AppState>,
    SuperAdmin(_): SuperAdmin,
    Query(q): Query<LookupListQuery>,
) -> Result<Json<Paged<DaerahItem>>, AppError> {
    admin_list(
        &state.db,
        &q,
        "ref_daerah",
        "kod, bandar_kod, nama, is_active",
        Some("bandar_kod"),
        "nama",
    )
    .await
}

pub async fn admin_list_mukim(
    State(state): State<AppState>,
    SuperAdmin(_): SuperAdmin,
    Query(q): Query<LookupListQuery>,
) -> Result<Json<Paged<MukimItem>>, AppError> {
    admin_list(
        &state.db,
        &q,
        "ref_mukim",
        "kod, daerah_kod, nama, is_active",
        Some("daerah_kod"),
        "nama",
    )
    .await
}

pub async fn admin_list_poskod(
    State(state): State<AppState>,
    SuperAdmin(_): SuperAdmin,
    Query(q): Query<LookupListQuery>,
) -> Result<Json<Paged<PoskodItem>>, AppError> {
    admin_list(
        &state.db,
        &q,
        "ref_poskod",
        "kod, bandar_kod, poskod, is_active",
        Some("bandar_kod"),
        "poskod",
    )
    .await
}

// =====================================================================
//  Utiliti CRUD
// =====================================================================

/// Jana kod anak daripada kod induk + singkatan nama (cth. "Petaling Jaya" → `PJ`).
/// Pertembungan kod ditangani oleh DB (unique violation → 409 Conflict).
fn child_kod(parent: &str, nama: &str) -> String {
    let slug: String = nama
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ')
        .collect::<String>()
        .split_whitespace()
        .map(|w| w.chars().next().unwrap_or('X').to_ascii_uppercase())
        .take(4)
        .collect();
    format!("{parent}-{slug}")
}

fn opt_trim(v: &Option<String>) -> &str {
    v.as_deref().unwrap_or("").trim()
}

// =====================================================================
//  ADMIN CRUD — NEGERI
// =====================================================================
pub async fn admin_create_negeri(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Json(p): Json<LookupPayload>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let kod = opt_trim(&p.kod).to_uppercase();
    let nama = opt_trim(&p.nama);
    if kod.is_empty() || nama.is_empty() {
        return Err(AppError::BadRequest("Kod & nama wajib.".into()));
    }
    if kod.len() > 10 || !kod.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(AppError::BadRequest(
            "Kod mesti alfanumerik, maksimum 10 aksara.".into(),
        ));
    }
    sqlx::query("INSERT INTO ref_negeri (kod, nama, is_active) VALUES ($1, $2, $3)")
        .bind(&kod)
        .bind(nama)
        .bind(p.is_active.unwrap_or(true))
        .execute(&state.db)
        .await?;
    audit_admin(
        &state,
        &me,
        &ctx,
        "CREATE",
        "LOOKUP",
        &format!("ref_negeri/{kod}"),
        &format!("Tambah negeri: {nama} ({kod})"),
    )
    .await;
    Ok((StatusCode::CREATED, Json(json!({ "status": "ok" }))))
}

pub async fn admin_update_negeri(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(kod): Path<String>,
    Json(p): Json<LookupPayload>,
) -> Result<Json<Value>, AppError> {
    let res = sqlx::query(
        "UPDATE ref_negeri SET nama = COALESCE($1, nama), is_active = COALESCE($2, is_active) WHERE kod = $3",
    ).bind(p.nama.as_deref()).bind(p.is_active).bind(&kod)
     .execute(&state.db).await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    audit_admin(
        &state,
        &me,
        &ctx,
        "UPDATE",
        "LOOKUP",
        &format!("ref_negeri/{kod}"),
        &format!("Kemaskini negeri: {kod}"),
    )
    .await;
    Ok(Json(json!({ "status": "ok" })))
}

pub async fn admin_delete_negeri(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(kod): Path<String>,
) -> Result<Json<Value>, AppError> {
    let res = sqlx::query("DELETE FROM ref_negeri WHERE kod = $1")
        .bind(&kod)
        .execute(&state.db)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    audit_admin(
        &state,
        &me,
        &ctx,
        "DELETE",
        "LOOKUP",
        &format!("ref_negeri/{kod}"),
        &format!("Padam negeri: {kod} (termasuk rekod anak)"),
    )
    .await;
    Ok(Json(json!({ "status": "ok" })))
}

// =====================================================================
//  ADMIN CRUD — BANDAR
// =====================================================================
pub async fn admin_create_bandar(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Json(p): Json<LookupPayload>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let nama = opt_trim(&p.nama);
    let par = opt_trim(&p.parent);
    if nama.is_empty() || par.is_empty() {
        return Err(AppError::BadRequest("Nama & negeri wajib.".into()));
    }
    let kod = child_kod(par, nama);

    sqlx::query("INSERT INTO ref_bandar (kod, negeri_kod, nama, is_active) VALUES ($1,$2,$3,$4)")
        .bind(&kod)
        .bind(par)
        .bind(nama)
        .bind(p.is_active.unwrap_or(true))
        .execute(&state.db)
        .await?;
    audit_admin(
        &state,
        &me,
        &ctx,
        "CREATE",
        "LOOKUP",
        &format!("ref_bandar/{kod}"),
        &format!("Tambah bandar: {nama} ({kod})"),
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "status": "ok", "kod": kod })),
    ))
}

pub async fn admin_update_bandar(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(kod): Path<String>,
    Json(p): Json<LookupPayload>,
) -> Result<Json<Value>, AppError> {
    let res = sqlx::query(
        "UPDATE ref_bandar SET nama = COALESCE($1, nama), is_active = COALESCE($2, is_active) WHERE kod = $3",
    ).bind(p.nama.as_deref()).bind(p.is_active).bind(&kod)
     .execute(&state.db).await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    audit_admin(
        &state,
        &me,
        &ctx,
        "UPDATE",
        "LOOKUP",
        &format!("ref_bandar/{kod}"),
        &format!("Kemaskini bandar: {kod}"),
    )
    .await;
    Ok(Json(json!({ "status": "ok" })))
}

pub async fn admin_delete_bandar(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(kod): Path<String>,
) -> Result<Json<Value>, AppError> {
    let res = sqlx::query("DELETE FROM ref_bandar WHERE kod = $1")
        .bind(&kod)
        .execute(&state.db)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    audit_admin(
        &state,
        &me,
        &ctx,
        "DELETE",
        "LOOKUP",
        &format!("ref_bandar/{kod}"),
        &format!("Padam bandar: {kod} (termasuk rekod anak)"),
    )
    .await;
    Ok(Json(json!({ "status": "ok" })))
}

// =====================================================================
//  ADMIN CRUD — DAERAH
// =====================================================================
pub async fn admin_create_daerah(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Json(p): Json<LookupPayload>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let nama = opt_trim(&p.nama);
    let par = opt_trim(&p.parent);
    if nama.is_empty() || par.is_empty() {
        return Err(AppError::BadRequest("Nama & bandar wajib.".into()));
    }
    let kod = child_kod(par, nama);

    sqlx::query("INSERT INTO ref_daerah (kod, bandar_kod, nama, is_active) VALUES ($1,$2,$3,$4)")
        .bind(&kod)
        .bind(par)
        .bind(nama)
        .bind(p.is_active.unwrap_or(true))
        .execute(&state.db)
        .await?;
    audit_admin(
        &state,
        &me,
        &ctx,
        "CREATE",
        "LOOKUP",
        &format!("ref_daerah/{kod}"),
        &format!("Tambah daerah: {nama} ({kod})"),
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "status": "ok", "kod": kod })),
    ))
}

pub async fn admin_update_daerah(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(kod): Path<String>,
    Json(p): Json<LookupPayload>,
) -> Result<Json<Value>, AppError> {
    let res = sqlx::query(
        "UPDATE ref_daerah SET nama = COALESCE($1, nama), is_active = COALESCE($2, is_active) WHERE kod = $3",
    ).bind(p.nama.as_deref()).bind(p.is_active).bind(&kod)
     .execute(&state.db).await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    audit_admin(
        &state,
        &me,
        &ctx,
        "UPDATE",
        "LOOKUP",
        &format!("ref_daerah/{kod}"),
        &format!("Kemaskini daerah: {kod}"),
    )
    .await;
    Ok(Json(json!({ "status": "ok" })))
}

pub async fn admin_delete_daerah(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(kod): Path<String>,
) -> Result<Json<Value>, AppError> {
    let res = sqlx::query("DELETE FROM ref_daerah WHERE kod = $1")
        .bind(&kod)
        .execute(&state.db)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    audit_admin(
        &state,
        &me,
        &ctx,
        "DELETE",
        "LOOKUP",
        &format!("ref_daerah/{kod}"),
        &format!("Padam daerah: {kod} (termasuk rekod anak)"),
    )
    .await;
    Ok(Json(json!({ "status": "ok" })))
}

// =====================================================================
//  ADMIN CRUD — MUKIM
// =====================================================================
pub async fn admin_create_mukim(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Json(p): Json<LookupPayload>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let nama = opt_trim(&p.nama);
    let par = opt_trim(&p.parent);
    if nama.is_empty() || par.is_empty() {
        return Err(AppError::BadRequest("Nama & daerah wajib.".into()));
    }
    let kod = child_kod(par, nama);

    sqlx::query("INSERT INTO ref_mukim (kod, daerah_kod, nama, is_active) VALUES ($1,$2,$3,$4)")
        .bind(&kod)
        .bind(par)
        .bind(nama)
        .bind(p.is_active.unwrap_or(true))
        .execute(&state.db)
        .await?;
    audit_admin(
        &state,
        &me,
        &ctx,
        "CREATE",
        "LOOKUP",
        &format!("ref_mukim/{kod}"),
        &format!("Tambah mukim: {nama} ({kod})"),
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "status": "ok", "kod": kod })),
    ))
}

pub async fn admin_update_mukim(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(kod): Path<String>,
    Json(p): Json<LookupPayload>,
) -> Result<Json<Value>, AppError> {
    let res = sqlx::query(
        "UPDATE ref_mukim SET nama = COALESCE($1, nama), is_active = COALESCE($2, is_active) WHERE kod = $3",
    ).bind(p.nama.as_deref()).bind(p.is_active).bind(&kod)
     .execute(&state.db).await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    audit_admin(
        &state,
        &me,
        &ctx,
        "UPDATE",
        "LOOKUP",
        &format!("ref_mukim/{kod}"),
        &format!("Kemaskini mukim: {kod}"),
    )
    .await;
    Ok(Json(json!({ "status": "ok" })))
}

pub async fn admin_delete_mukim(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(kod): Path<String>,
) -> Result<Json<Value>, AppError> {
    let res = sqlx::query("DELETE FROM ref_mukim WHERE kod = $1")
        .bind(&kod)
        .execute(&state.db)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    audit_admin(
        &state,
        &me,
        &ctx,
        "DELETE",
        "LOOKUP",
        &format!("ref_mukim/{kod}"),
        &format!("Padam mukim: {kod} (termasuk rekod anak)"),
    )
    .await;
    Ok(Json(json!({ "status": "ok" })))
}

// =====================================================================
//  ADMIN CRUD — POSKOD
// =====================================================================
pub async fn admin_create_poskod(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Json(p): Json<LookupPayload>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let poskod = opt_trim(&p.poskod);
    let par = opt_trim(&p.parent);
    if poskod.is_empty() || par.is_empty() {
        return Err(AppError::BadRequest("Poskod & bandar wajib.".into()));
    }
    if poskod.len() > 10 || !poskod.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::BadRequest(
            "Poskod mesti digit sahaja (maksimum 10).".into(),
        ));
    }
    let kod = format!("{par}-{poskod}");

    sqlx::query("INSERT INTO ref_poskod (kod, bandar_kod, poskod, is_active) VALUES ($1,$2,$3,$4)")
        .bind(&kod)
        .bind(par)
        .bind(poskod)
        .bind(p.is_active.unwrap_or(true))
        .execute(&state.db)
        .await?;
    audit_admin(
        &state,
        &me,
        &ctx,
        "CREATE",
        "LOOKUP",
        &format!("ref_poskod/{kod}"),
        &format!("Tambah poskod: {poskod} ({kod})"),
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "status": "ok", "kod": kod })),
    ))
}

pub async fn admin_update_poskod(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(kod): Path<String>,
    Json(p): Json<LookupPayload>,
) -> Result<Json<Value>, AppError> {
    if let Some(pk) = p.poskod.as_deref() {
        if pk.len() > 10 || !pk.chars().all(|c| c.is_ascii_digit()) {
            return Err(AppError::BadRequest(
                "Poskod mesti digit sahaja (maksimum 10).".into(),
            ));
        }
    }
    let res = sqlx::query(
        "UPDATE ref_poskod SET poskod = COALESCE($1, poskod), is_active = COALESCE($2, is_active) WHERE kod = $3",
    ).bind(p.poskod.as_deref()).bind(p.is_active).bind(&kod)
     .execute(&state.db).await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    audit_admin(
        &state,
        &me,
        &ctx,
        "UPDATE",
        "LOOKUP",
        &format!("ref_poskod/{kod}"),
        &format!("Kemaskini poskod: {kod}"),
    )
    .await;
    Ok(Json(json!({ "status": "ok" })))
}

pub async fn admin_delete_poskod(
    State(state): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(kod): Path<String>,
) -> Result<Json<Value>, AppError> {
    let res = sqlx::query("DELETE FROM ref_poskod WHERE kod = $1")
        .bind(&kod)
        .execute(&state.db)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    audit_admin(
        &state,
        &me,
        &ctx,
        "DELETE",
        "LOOKUP",
        &format!("ref_poskod/{kod}"),
        &format!("Padam poskod: {kod}"),
    )
    .await;
    Ok(Json(json!({ "status": "ok" })))
}
