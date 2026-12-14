use axum::{
    extract::ConnectInfo,
    extract::{Path, Query, State},
    http::StatusCode,
    response::Html,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    app::html_page,
    error::AppError,
    handlers::auth::hash_password_async,
    middleware::{rate_limit::client_ip, AdminPage, AdminUser, SuperAdmin},
    models::{perms, PagedUsers, UserView, USER_VIEW_COLUMNS},
    services::log_audit,
    services::validation::{mask_no_kp, normalize_no_kp_opt},
    services::{fetch_user_view, roles_grant, validate_roles},
    state::AppState,
};
use std::net::SocketAddr;

/// Topeng No. KP bagi pemanggil yang BUKAN Super Admin (minimum pendedahan PII).
fn mask_view(mut u: UserView, viewer_is_super: bool) -> UserView {
    if !viewer_is_super {
        u.no_kp = u.no_kp.as_deref().map(mask_no_kp);
    }
    u
}

/// Status pengguna yang sah.
fn validate_status(s: Option<&str>) -> Result<Option<&str>, AppError> {
    match s.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(v @ ("AKTIF" | "TIDAK_AKTIF")) => Ok(Some(v)),
        Some(_) => Err(AppError::BadRequest(
            "Status tidak sah (AKTIF / TIDAK_AKTIF).".into(),
        )),
    }
}

// ---------------------------------------------------------------------
//  Halaman
// ---------------------------------------------------------------------
// Halaman dashboard — PageUser
pub async fn dashboard_page(State(s): State<AppState>, AdminPage(u): AdminPage) -> Html<String> {
    tracing::debug!("Dashboard diakses oleh {} ({})", u.nama_penuh, u.role);
    html_page(
        include_str!("../../templates/admin_dashboard.html"),
        &s.app_name,
    )
}

pub async fn pengguna_page(State(s): State<AppState>, AdminPage(_): AdminPage) -> Html<String> {
    html_page(include_str!("../../templates/pengguna.html"), &s.app_name)
}

// ---------------------------------------------------------------------
//  GET /api/admin/pengguna  ?page=1&per_page=10&q=&role=
// ---------------------------------------------------------------------
fn default_page() -> i64 {
    1
}
fn default_per_page() -> i64 {
    5
} // ← 15 → 5

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    #[serde(default = "default_page")]
    pub page: i64,
    #[serde(default = "default_per_page")]
    pub per_page: i64,
    pub q: Option<String>,
    pub role: Option<String>,
}

pub async fn list_pengguna(
    State(state): State<AppState>,
    AdminUser(u): AdminUser, // ← nama `u` bukan `_`
    Query(q): Query<ListQuery>,
) -> Result<Json<PagedUsers>, AppError> {
    tracing::debug!("Senarai pengguna diminta oleh {}", u.nama_penuh);
    let page = q.page.max(1);
    let per_page = q.per_page.clamp(1, 50); // ← 100 → 50
    let offset = (page - 1) * per_page;

    let search = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let role = q.role.as_deref().filter(|s| !s.is_empty());

    let total: (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*) FROM users
           WHERE ($1::text IS NULL OR nama_penuh ILIKE '%'||$1||'%' OR emel ILIKE '%'||$1||'%')
             AND ($2::text IS NULL
                  OR EXISTS (SELECT 1 FROM user_roles ur2
                              WHERE ur2.user_id = users.id
                                AND ur2.role_kod = $2))"#,
    )
    .bind(search)
    .bind(role)
    .fetch_one(&state.db)
    .await?;

    let list_sql = format!(
        r#"SELECT {USER_VIEW_COLUMNS}
           FROM users u
           WHERE ($1::text IS NULL OR u.nama_penuh ILIKE '%'||$1||'%'
                                  OR u.emel       ILIKE '%'||$1||'%')
             AND ($2::text IS NULL
                                  OR EXISTS (SELECT 1 FROM user_roles ur2
                                              WHERE ur2.user_id = u.id
                                                AND ur2.role_kod = $2))
           ORDER BY u.created_at DESC
           LIMIT $3 OFFSET $4"#
    );
    let data: Vec<UserView> = sqlx::query_as(&list_sql)
        .bind(search)
        .bind(role)
        .bind(per_page)
        .bind(offset)
        .fetch_all(&state.db)
        .await?;

    let viewer_super = u.is_super();
    let data: Vec<UserView> = data
        .into_iter()
        .map(|d| mask_view(d, viewer_super))
        .collect();

    let total_pages = ((total.0 as f64) / (per_page as f64)).ceil() as i64;
    Ok(Json(PagedUsers {
        data,
        total: total.0,
        page,
        per_page,
        total_pages,
    }))
}

// ---------------------------------------------------------------------
//  POST /api/admin/pengguna  (Super Admin sahaja)
// ---------------------------------------------------------------------
#[derive(Debug, Deserialize)]
pub struct CreateUserPayload {
    pub nama_penuh: String,
    pub emel: String,
    pub no_telefon: Option<String>,
    pub jabatan: Option<String>,
    pub kata_laluan: String,
    pub roles: Vec<String>, // ← tukar
}

pub async fn create_pengguna(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: axum::http::HeaderMap,
    SuperAdmin(me): SuperAdmin,
    Json(p): Json<CreateUserPayload>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    me.require(perms::PENGGUNA_URUS)?;
    let nama = p.nama_penuh.trim();
    let emel = p.emel.trim().to_lowercase();

    if nama.len() < 3 {
        return Err(AppError::BadRequest("Nama terlalu pendek.".into()));
    }
    if !emel.contains('@') {
        return Err(AppError::BadRequest("Emel tidak sah.".into()));
    }
    crate::services::password_meets_policy(&p.kata_laluan)?;

    // Sahkan roles
    let roles = validate_roles(&state.db, &p.roles).await?;

    // Semak emel telah wujud
    let wujud: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM users WHERE emel = $1")
        .bind(&emel)
        .fetch_optional(&state.db)
        .await?;
    if wujud.is_some() {
        return Err(AppError::BadRequest("Emel telah wujud.".into()));
    }

    let hash = hash_password_async(p.kata_laluan.clone()).await?;
    crate::handlers::jabatan::validate_jabatan_nama(&state.db, p.jabatan.as_deref()).await?;

    // ⭐ Transaction — semua DALAM tx
    let mut tx = state.db.begin().await?;

    // 1. Insert user. Kata laluan ditetapkan oleh admin → pengguna WAJIB menukarnya
    //    semasa login pertama.
    let (user_id,): (Uuid,) = sqlx::query_as(
        r#"INSERT INTO users
              (nama_penuh, emel, no_telefon, jabatan, kata_laluan_hash, status,
               require_password_change)
           VALUES ($1, $2, $3, $4, $5, 'AKTIF', TRUE)
           RETURNING id"#,
    )
    .bind(nama)
    .bind(&emel)
    .bind(p.no_telefon.as_deref())
    .bind(p.jabatan.as_deref())
    .bind(&hash)
    .fetch_one(&mut *tx)
    .await?;

    // 2. Insert SEMUA role yang admin pilih
    for r in &roles {
        sqlx::query("INSERT INTO user_roles (user_id, role_kod) VALUES ($1, $2)")
            .bind(user_id)
            .bind(r)
            .execute(&mut *tx)
            .await?;
    }

    tx.commit().await?;

    // Audit log
    let ua = headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    log_audit(
        &state.db,
        Some(me.id),
        Some(&me.nama_penuh),
        "CREATE",
        "USER",
        Some(&format!("users/{user_id}")),
        Some(&format!(
            "Tambah pengguna: {} (roles: {})",
            nama,
            roles.join(", ")
        )),
        Some(&client_ip(&headers, &addr, state.trust_proxy).to_string()),
        ua.as_deref(),
    )
    .await;

    // ⭐ Fetch semula dengan roles lengkap
    let user_full = fetch_user_view(&state.db, user_id)
        .await?
        .ok_or(AppError::NotFound)?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "status":   "ok",
            "pengguna": user_full,
        })),
    ))
}

// ---------------------------------------------------------------------
//  DELETE /api/admin/pengguna/:id  (Super Admin; tak boleh padam diri)
// ---------------------------------------------------------------------
pub async fn delete_pengguna(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: axum::http::HeaderMap,
    SuperAdmin(me): SuperAdmin,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, AppError> {
    me.require(perms::PENGGUNA_URUS)?;
    if id == me.id {
        return Err(AppError::BadRequest(
            "Tidak boleh padam akaun sendiri.".into(),
        ));
    }

    let target: Option<(String, String)> =
        sqlx::query_as("SELECT nama_penuh, emel FROM users WHERE id = $1")
            .bind(id)
            .fetch_optional(&state.db)
            .await?;

    let Some((nama, emel)) = target else {
        return Err(AppError::NotFound);
    };

    let res = sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(id)
        .execute(&state.db)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }

    log_audit(
        &state.db,
        Some(me.id),
        Some(&me.nama_penuh),
        "DELETE",
        "USER",
        Some(&format!("users/{id}")),
        Some(&format!("Padam pengguna: {nama} <{emel}>")),
        Some(&client_ip(&headers, &addr, state.trust_proxy).to_string()),
        None,
    )
    .await;

    Ok(Json(json!({ "status": "ok" })))
}

// ---------------------------------------------------------------------
//  GET /api/admin/roles
// ---------------------------------------------------------------------
pub async fn list_roles(
    State(state): State<AppState>,
    AdminUser(u): AdminUser, // ← nama `u`
) -> Result<Json<Vec<Value>>, AppError> {
    tracing::debug!("Senarai peranan diminta oleh {}", u.nama_penuh);
    type RoleRow = (String, String, Option<String>, i32, bool, bool, Vec<String>);
    let rows: Vec<RoleRow> = sqlx::query_as(
        "SELECT kod::text, label, keterangan, tahap, is_system, is_default, kebenaran::text[]
           FROM roles ORDER BY tahap DESC, kod",
    )
    .fetch_all(&state.db)
    .await?;

    Ok(Json(
        rows.into_iter()
            .map(
                |(kod, label, ket, tahap, is_system, is_default, kebenaran)| {
                    json!({
                        "kod": kod, "label": label, "keterangan": ket, "tahap": tahap,
                        "is_system": is_system, "is_default": is_default, "kebenaran": kebenaran,
                    })
                },
            )
            .collect(),
    ))
}

// ---------------------------------------------------------------------
//  GET /api/roles — kod, label & tahap peranan (untuk label/lencana UI).
//  Tidak mendedahkan senarai kebenaran; hanya perlu log masuk.
// ---------------------------------------------------------------------
pub async fn public_roles(
    State(state): State<AppState>,
    _user: crate::middleware::AuthUser,
) -> Result<Json<Vec<Value>>, AppError> {
    let rows: Vec<(String, String, i32, bool)> = sqlx::query_as(
        "SELECT kod::text, label, tahap, ('*' = ANY(kebenaran)) FROM roles ORDER BY tahap DESC, kod"
    ).fetch_all(&state.db).await?;
    Ok(Json(
        rows.into_iter()
            .map(|(kod, label, tahap, is_super)| {
                json!({
                    "kod": kod, "label": label, "tahap": tahap, "is_super": is_super,
                })
            })
            .collect(),
    ))
}
// =====================================================================
//  GET /api/admin/pengguna/:id  — Detail satu pengguna
// =====================================================================
pub async fn get_pengguna(
    State(state): State<AppState>,
    AdminUser(viewer): AdminUser,
    Path(id): Path<Uuid>,
) -> Result<Json<UserView>, AppError> {
    let row = fetch_user_view(&state.db, id).await?;

    row.map(|u| Json(mask_view(u, viewer.is_super())))
        .ok_or(AppError::NotFound)
}

// =====================================================================
//  PATCH /api/admin/pengguna/:id  — Kemaskini pengguna (Super Admin)
//  Field yang BOLEH diubah: nama_penuh, no_telefon, no_kp, jabatan, role,
//  status, dan kata_laluan (opsional — reset).
//  Field yang TIDAK BOLEH diubah: id, emel.
// =====================================================================
#[derive(Debug, Deserialize)]
pub struct UpdateUserPayload {
    pub nama_penuh: String,
    pub no_telefon: Option<String>,
    pub no_kp: Option<String>,
    pub jabatan: Option<String>,
    pub roles: Vec<String>, // ← tukar
    pub status: Option<String>,
    pub kata_laluan: Option<String>,
}

pub async fn update_pengguna(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: axum::http::HeaderMap,
    SuperAdmin(me): SuperAdmin,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdateUserPayload>,
) -> Result<Json<Value>, AppError> {
    me.require(perms::PENGGUNA_URUS)?;
    let nama = p.nama_penuh.trim();
    if nama.len() < 3 {
        return Err(AppError::BadRequest("Nama terlalu pendek.".into()));
    }

    let roles = validate_roles(&state.db, &p.roles).await?;
    let status = validate_status(p.status.as_deref())?;
    let no_kp = normalize_no_kp_opt(p.no_kp.as_deref())?;

    // Halang admin buang role SUPER_ADMIN dari diri sendiri
    if id == me.id && !roles_grant(&state.db, &roles, perms::SEMUA).await? {
        return Err(AppError::BadRequest(
            "Anda tidak boleh buang peranan Super Admin dari akaun sendiri.".into(),
        ));
    }
    // Halang admin nyahaktifkan akaun sendiri
    if id == me.id && status == Some("TIDAK_AKTIF") {
        return Err(AppError::BadRequest(
            "Anda tidak boleh menyahaktifkan akaun sendiri.".into(),
        ));
    }

    // Semak user wujud
    let exists: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM users WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.db)
        .await?;
    if exists.is_none() {
        return Err(AppError::NotFound);
    }

    // Hash kata laluan jika ada
    let hash_opt = match p.kata_laluan.as_deref() {
        Some(pw) if !pw.trim().is_empty() => {
            crate::services::password_meets_policy(pw)?;
            Some(hash_password_async(pw.to_owned()).await?)
        }
        _ => None,
    };
    let ubah_pw = hash_opt.is_some();
    crate::handlers::jabatan::validate_jabatan_nama(&state.db, p.jabatan.as_deref()).await?;

    // ⭐ Transaction
    let mut tx = state.db.begin().await?;

    sqlx::query(
        r#"
        UPDATE users SET
            nama_penuh        = $1,
            no_telefon        = $2,
            no_kp             = $3,
            jabatan           = $4,
            status            = COALESCE($5, status),
            kata_laluan_hash  = COALESCE($6::text, kata_laluan_hash),
            require_password_change = CASE
                WHEN $7::bool THEN TRUE
                ELSE require_password_change
            END,
            -- Reset kata laluan oleh admin: batalkan semua sesi sedia ada & buka kunci akaun
            session_version   = CASE WHEN $7::bool THEN session_version + 1 ELSE session_version END,
            failed_attempts   = CASE WHEN $7::bool THEN 0 ELSE failed_attempts END,
            locked_until      = CASE WHEN $7::bool THEN NULL ELSE locked_until END,
            updated_at        = NOW()
        WHERE id = $8
        "#,
    )
    .bind(nama)
    .bind(p.no_telefon.as_deref())
    .bind(no_kp.as_deref())
    .bind(p.jabatan.as_deref())
    .bind(status)
    .bind(hash_opt.as_deref())
    .bind(ubah_pw)
    .bind(id)
    .execute(&mut *tx).await?;

    // Sync user_roles: DELETE semua, INSERT semula
    sqlx::query("DELETE FROM user_roles WHERE user_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;

    for r in &roles {
        sqlx::query("INSERT INTO user_roles (user_id, role_kod) VALUES ($1, $2)")
            .bind(id)
            .bind(r)
            .execute(&mut *tx)
            .await?;
    }

    tx.commit().await?;

    // Audit
    let ua = headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let detail = if ubah_pw {
        format!("Kemaskini pengguna: {nama} (reset kata laluan)")
    } else {
        format!("Kemaskini pengguna: {nama}")
    };
    log_audit(
        &state.db,
        Some(me.id),
        Some(&me.nama_penuh),
        "UPDATE",
        "USER",
        Some(&format!("users/{id}")),
        Some(&detail),
        Some(&client_ip(&headers, &addr, state.trust_proxy).to_string()),
        ua.as_deref(),
    )
    .await;

    // Fetch semula
    let user = fetch_user_view(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;

    Ok(Json(json!({
        "status": "ok",
        "mesej":  if ubah_pw {
            "Pengguna dikemaskini. Kata laluan direset — pengguna perlu tukar semasa log masuk."
        } else {
            "Pengguna berjaya dikemaskini."
        },
        "pengguna": user,
    })))
}
