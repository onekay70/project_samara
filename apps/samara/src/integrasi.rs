//! Integrasi app-ke-app: API key + skop + webhook (tanpa kongsi DB).
//!
//! - Pentadbir urus klien di `/api/admin/integration/*` (sesi).
//! - Sistem luar panggil `/api/integration/v1/*` dengan header `X-Api-Key`.
//! - OpenAPI: `/api/openapi.json` + UI `/api/docs`.

use async_trait::async_trait;
use axum::{
    extract::{FromRequestParts, Path, Query, State},
    http::{header, request::Parts, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::get,
    Json, Router,
};
use chrono::{DateTime, Utc};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::FromRow;
use std::net::{IpAddr, SocketAddr};
use tokio::net::lookup_host;
use uuid::Uuid;

use samara_core::{
    app::{env_flag, html_page},
    error::AppError,
    middleware::{audit_admin, AuthUser, ClientCtx, SuperAdmin, SuperAdminPage},
    services::modules,
    state::AppState,
};

pub const KOD: &str = "docs_api";
pub const KOD_ADMIN: &str = "integrasi_admin";

pub mod scopes {
    pub const INVENTORI_BACA: &str = "inventori.baca";
    pub const ADUAN_BACA: &str = "aduan.baca";
    pub const ADUAN_TULIS: &str = "aduan.tulis";
    pub const WEBHOOK_URUS: &str = "webhook.urus";
}

pub mod events {
    pub const ADUAN_CREATED: &str = "aduan.created";
    pub const ADUAN_STATUS: &str = "aduan.status_changed";
    pub const PEMINJAMAN_CREATED: &str = "peminjaman.created";
    pub const PEMINJAMAN_STATUS: &str = "peminjaman.status_changed";
}

const OPENAPI: &str = include_str!("../static/openapi.json");
const OPENAPI_REGISTRY: &str = include_str!("../static/openapi.registry.json");
const PAGE: &str = include_str!("../templates/docs_api.html");
const ADMIN_PAGE: &str = include_str!("../templates/integrasi_admin.html");

/// Gabung OpenAPI produk + pecahan Registry (paths/tags/x-samara-registry-modules).
fn merged_openapi_json() -> String {
    let Ok(mut base) = serde_json::from_str::<Value>(OPENAPI) else {
        return OPENAPI.to_string();
    };
    let Ok(reg) = serde_json::from_str::<Value>(OPENAPI_REGISTRY) else {
        return OPENAPI.to_string();
    };

    if let (Some(base_tags), Some(Value::Array(reg_tags))) = (base.get_mut("tags"), reg.get("tags"))
    {
        if let Some(arr) = base_tags.as_array_mut() {
            for t in reg_tags {
                if !arr.iter().any(|x| x.get("name") == t.get("name")) {
                    arr.push(t.clone());
                }
            }
        }
    }
    if let (Some(base_paths), Some(Value::Object(reg_paths))) =
        (base.get_mut("paths"), reg.get("paths"))
    {
        if let Some(obj) = base_paths.as_object_mut() {
            for (k, v) in reg_paths {
                obj.insert(k.clone(), v.clone());
            }
        }
    }
    if let Some(mods) = reg.get("x-samara-registry-modules") {
        base.as_object_mut()
            .map(|o| o.insert("x-samara-registry-modules".into(), mods.clone()));
    }
    serde_json::to_string_pretty(&base).unwrap_or_else(|_| OPENAPI.to_string())
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct ClientRow {
    pub id: Uuid,
    pub kod: String,
    pub nama: String,
    pub api_key_hint: String,
    pub skop: Vec<String>,
    pub is_enabled: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct WebhookRow {
    pub id: Uuid,
    pub client_id: Uuid,
    pub url: String,
    pub events: Vec<String>,
    pub is_enabled: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct IntegrationAuth {
    pub client_id: Uuid,
    pub kod: String,
    pub skop: Vec<String>,
}

impl IntegrationAuth {
    pub fn require(&self, scope: &str) -> Result<(), AppError> {
        if self.skop.iter().any(|s| s == scope || s == "*") {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    }
}

#[async_trait]
impl FromRequestParts<AppState> for IntegrationAuth {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        modules::ensure_enabled(state, KOD).await?;
        let raw = extract_api_key(&parts.headers).ok_or(AppError::Unauthorized)?;
        if raw.len() < 16 {
            return Err(AppError::Unauthorized);
        }
        let hash = hash_api_key(&raw);
        let row: Option<(Uuid, String, Vec<String>, bool)> = sqlx::query_as(
            r#"SELECT id, kod, skop, is_enabled FROM integration_clients
               WHERE api_key_hash = $1"#,
        )
        .bind(&hash)
        .fetch_optional(&state.db)
        .await?;
        let Some((id, kod, skop, enabled)) = row else {
            return Err(AppError::Unauthorized);
        };
        if !enabled {
            return Err(AppError::Forbidden);
        }
        let _ = sqlx::query("UPDATE integration_clients SET last_used_at = NOW() WHERE id = $1")
            .bind(id)
            .execute(&state.db)
            .await;
        Ok(IntegrationAuth {
            client_id: id,
            kod,
            skop,
        })
    }
}

fn extract_api_key(headers: &HeaderMap) -> Option<String> {
    if let Some(v) = headers.get("x-api-key").and_then(|v| v.to_str().ok()) {
        let t = v.trim();
        if !t.is_empty() {
            return Some(t.to_owned());
        }
    }
    let auth = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let t = auth.strip_prefix("Bearer ").unwrap_or(auth).trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_owned())
    }
}

fn hash_api_key(raw: &str) -> String {
    let mut h = Sha256::new();
    h.update(raw.as_bytes());
    hex::encode(h.finalize())
}

fn generate_api_key() -> String {
    let mut bytes = [0u8; 24];
    rand::thread_rng().fill_bytes(&mut bytes);
    format!("smk_{}", hex::encode(bytes))
}

fn hint(raw: &str) -> String {
    if raw.len() <= 8 {
        "****".into()
    } else {
        format!("{}…{}", &raw[..4], &raw[raw.len() - 4..])
    }
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/docs-api", get(docs_page))
        .route("/admin/integrasi", get(admin_integrasi_page))
        .route("/api/openapi.json", get(openapi_json))
        .route("/api/docs", get(docs_redirect))
        // Admin (sesi)
        .route(
            "/api/admin/integration/clients",
            get(admin_list_clients).post(admin_create_client),
        )
        .route(
            "/api/admin/integration/clients/:id",
            get(admin_get_client).delete(admin_delete_client),
        )
        .route(
            "/api/admin/integration/clients/:id/webhooks",
            get(admin_list_webhooks).post(admin_create_webhook),
        )
        .route(
            "/api/admin/integration/webhooks/:id",
            axum::routing::delete(admin_delete_webhook),
        )
        // Integration API (API key)
        .route("/api/integration/v1/ping", get(integ_ping))
        .route(
            "/api/integration/v1/inventori/aset",
            get(integ_inventori_list),
        )
        .route(
            "/api/integration/v1/aduan",
            get(integ_aduan_list).post(integ_aduan_create),
        )
}

async fn openapi_json(
    State(s): State<AppState>,
    SuperAdmin(_): SuperAdmin,
) -> Result<Response, AppError> {
    modules::ensure_enabled(&s, KOD).await?;
    Ok((
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        merged_openapi_json(),
    )
        .into_response())
}

/// Halaman dalam shell admin — Super Admin sahaja.
async fn docs_page(
    State(s): State<AppState>,
    SuperAdminPage(_): SuperAdminPage,
) -> Result<Html<String>, AppError> {
    modules::ensure_enabled(&s, KOD).await?;
    Ok(html_page(PAGE, &s.app_name))
}

async fn admin_integrasi_page(
    State(s): State<AppState>,
    SuperAdminPage(_): SuperAdminPage,
) -> Result<Html<String>, AppError> {
    modules::ensure_enabled(&s, KOD_ADMIN).await?;
    Ok(html_page(ADMIN_PAGE, &s.app_name))
}

/// Alias lama → shell dalam app.
async fn docs_redirect() -> Response {
    (
        StatusCode::TEMPORARY_REDIRECT,
        [(header::LOCATION, "/docs-api")],
    )
        .into_response()
}

fn require_admin(u: &AuthUser) -> Result<(), AppError> {
    if u.is_super() {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

#[derive(Debug, Deserialize)]
pub struct CreateClientBody {
    pub kod: String,
    pub nama: String,
    #[serde(default)]
    pub skop: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateWebhookBody {
    pub url: String,
    #[serde(default)]
    pub events: Vec<String>,
    pub secret: Option<String>,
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
    20
}

#[derive(Debug, Deserialize)]
pub struct IntegAduanCreate {
    pub tajuk: String,
    pub perihal: String,
    pub kategori: Option<String>,
}

async fn admin_list_clients(
    State(s): State<AppState>,
    u: AuthUser,
) -> Result<Json<Value>, AppError> {
    modules::ensure_enabled(&s, KOD_ADMIN).await?;
    require_admin(&u)?;
    let rows: Vec<ClientRow> = sqlx::query_as(
        r#"SELECT id, kod, nama, api_key_hint, skop, is_enabled, created_at, updated_at, last_used_at
           FROM integration_clients ORDER BY kod"#,
    )
    .fetch_all(&s.db).await?;
    Ok(Json(json!({ "data": rows })))
}

async fn admin_get_client(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ClientRow>, AppError> {
    modules::ensure_enabled(&s, KOD_ADMIN).await?;
    require_admin(&u)?;
    let row: Option<ClientRow> = sqlx::query_as(
        r#"SELECT id, kod, nama, api_key_hint, skop, is_enabled, created_at, updated_at, last_used_at
           FROM integration_clients WHERE id = $1"#,
    )
    .bind(id).fetch_optional(&s.db).await?;
    Ok(Json(row.ok_or(AppError::NotFound)?))
}

async fn admin_create_client(
    State(s): State<AppState>,
    me: AuthUser,
    ctx: ClientCtx,
    Json(p): Json<CreateClientBody>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    modules::ensure_enabled(&s, KOD_ADMIN).await?;
    require_admin(&me)?;
    let kod = p.kod.trim().to_uppercase();
    let nama = p.nama.trim();
    if kod.len() < 2 || nama.len() < 2 {
        return Err(AppError::BadRequest("Kod dan nama wajib.".into()));
    }
    let skop = if p.skop.is_empty() {
        vec![scopes::INVENTORI_BACA.into(), scopes::ADUAN_BACA.into()]
    } else {
        p.skop
    };
    let raw = generate_api_key();
    let hash = hash_api_key(&raw);
    let hint = hint(&raw);

    let row: ClientRow = sqlx::query_as(
        r#"INSERT INTO integration_clients (kod, nama, api_key_hash, api_key_hint, skop)
           VALUES ($1,$2,$3,$4,$5)
           RETURNING id, kod, nama, api_key_hint, skop, is_enabled, created_at, updated_at, last_used_at"#,
    )
    .bind(&kod).bind(nama).bind(&hash).bind(&hint).bind(&skop)
    .fetch_one(&s.db).await?;

    audit_admin(
        &s,
        &me,
        &ctx,
        "CREATE",
        "INTEGRASI",
        &format!("integration_clients/{}", row.id),
        &format!("Cipta klien integrasi {}", row.kod),
    )
    .await;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "client": row,
            "api_key": raw,
            "amaran": "Simpan api_key sekarang — tidak akan dipaparkan semula.",
        })),
    ))
}

async fn admin_delete_client(
    State(s): State<AppState>,
    me: AuthUser,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    modules::ensure_enabled(&s, KOD_ADMIN).await?;
    require_admin(&me)?;
    let prev: Option<(String,)> =
        sqlx::query_as("SELECT kod FROM integration_clients WHERE id = $1")
            .bind(id)
            .fetch_optional(&s.db)
            .await?;
    let Some((kod,)) = prev else {
        return Err(AppError::NotFound);
    };
    sqlx::query("DELETE FROM integration_clients WHERE id = $1")
        .bind(id)
        .execute(&s.db)
        .await?;
    audit_admin(
        &s,
        &me,
        &ctx,
        "DELETE",
        "INTEGRASI",
        &format!("integration_clients/{id}"),
        &format!("Padam klien integrasi {kod}"),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

async fn admin_list_webhooks(
    State(s): State<AppState>,
    u: AuthUser,
    Path(client_id): Path<Uuid>,
) -> Result<Json<Value>, AppError> {
    modules::ensure_enabled(&s, KOD_ADMIN).await?;
    require_admin(&u)?;
    let rows: Vec<WebhookRow> = sqlx::query_as(
        r#"SELECT id, client_id, url, events, is_enabled, created_at, updated_at
           FROM integration_webhooks WHERE client_id = $1 ORDER BY created_at"#,
    )
    .bind(client_id)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(json!({ "data": rows })))
}

async fn admin_create_webhook(
    State(s): State<AppState>,
    me: AuthUser,
    ctx: ClientCtx,
    Path(client_id): Path<Uuid>,
    Json(p): Json<CreateWebhookBody>,
) -> Result<(StatusCode, Json<WebhookRow>), AppError> {
    modules::ensure_enabled(&s, KOD_ADMIN).await?;
    require_admin(&me)?;
    let (url, _) = webhook_destination(&p.url).await.map_err(|_| {
        AppError::BadRequest(
            "URL webhook mesti HTTPS dan menuju alamat awam (HTTP localhost hanya untuk ujian setempat).".into(),
        )
    })?;
    let events = if p.events.is_empty() {
        vec![
            events::ADUAN_CREATED.into(),
            events::ADUAN_STATUS.into(),
            events::PEMINJAMAN_CREATED.into(),
            events::PEMINJAMAN_STATUS.into(),
        ]
    } else {
        p.events
    };
    let exists: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM integration_clients WHERE id = $1")
            .bind(client_id)
            .fetch_optional(&s.db)
            .await?;
    if exists.is_none() {
        return Err(AppError::NotFound);
    }

    let secret_store = match p.secret.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(plain) => {
            Some(
                crate::webhook_crypto::encrypt_secret(plain).map_err(AppError::Internal)?,
            )
        }
        None => None,
    };

    let row: WebhookRow = sqlx::query_as(
        r#"INSERT INTO integration_webhooks (client_id, url, events, secret)
           VALUES ($1,$2,$3,$4)
           RETURNING id, client_id, url, events, is_enabled, created_at, updated_at"#,
    )
    .bind(client_id)
    .bind(url.as_str())
    .bind(&events)
    .bind(secret_store.as_deref())
    .fetch_one(&s.db)
    .await?;

    audit_admin(
        &s,
        &me,
        &ctx,
        "CREATE",
        "INTEGRASI",
        &format!("integration_webhooks/{}", row.id),
        &format!("Webhook untuk klien {client_id}"),
    )
    .await;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn admin_delete_webhook(
    State(s): State<AppState>,
    me: AuthUser,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    modules::ensure_enabled(&s, KOD_ADMIN).await?;
    require_admin(&me)?;
    let n = sqlx::query("DELETE FROM integration_webhooks WHERE id = $1")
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
        "INTEGRASI",
        &format!("integration_webhooks/{id}"),
        "Padam webhook",
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

async fn integ_ping(auth: IntegrationAuth) -> Result<Json<Value>, AppError> {
    Ok(Json(json!({
        "status": "ok",
        "client": auth.kod,
        "skop": auth.skop,
        "at": Utc::now().to_rfc3339(),
    })))
}

async fn integ_inventori_list(
    State(s): State<AppState>,
    auth: IntegrationAuth,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, AppError> {
    auth.require(scopes::INVENTORI_BACA)?;
    let page = q.page.max(1);
    let pp = q.per_page.clamp(1, 100);
    let offset = (page - 1) * pp;
    let needle = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let status = q.status.as_deref().map(str::trim).filter(|s| !s.is_empty());

    let (total,): (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*) FROM inventori_aset
           WHERE ($1::text IS NULL OR kod ILIKE '%'||$1||'%' OR nama ILIKE '%'||$1||'%')
             AND ($2::text IS NULL OR status = $2)"#,
    )
    .bind(needle)
    .bind(status)
    .fetch_one(&s.db)
    .await?;

    #[derive(FromRow, Serialize)]
    struct Row {
        id: Uuid,
        kod: String,
        nama: String,
        kategori: Option<String>,
        lokasi: Option<String>,
        status: String,
        kuantiti: i32,
        updated_at: DateTime<Utc>,
    }
    let rows: Vec<Row> = sqlx::query_as(
        r#"SELECT id, kod, nama, kategori, lokasi, status, kuantiti, updated_at
           FROM inventori_aset
           WHERE ($1::text IS NULL OR kod ILIKE '%'||$1||'%' OR nama ILIKE '%'||$1||'%')
             AND ($2::text IS NULL OR status = $2)
           ORDER BY kod LIMIT $3 OFFSET $4"#,
    )
    .bind(needle)
    .bind(status)
    .bind(pp)
    .bind(offset)
    .fetch_all(&s.db)
    .await?;

    Ok(Json(json!({
        "data": rows, "page": page, "per_page": pp, "total": total,
    })))
}

async fn integ_aduan_list(
    State(s): State<AppState>,
    auth: IntegrationAuth,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, AppError> {
    auth.require(scopes::ADUAN_BACA)?;
    let page = q.page.max(1);
    let pp = q.per_page.clamp(1, 100);
    let offset = (page - 1) * pp;
    let needle = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let status = q.status.as_deref().map(str::trim).filter(|s| !s.is_empty());

    let (total,): (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*) FROM aduan
           WHERE ($1::text IS NULL OR tajuk ILIKE '%'||$1||'%' OR perihal ILIKE '%'||$1||'%')
             AND ($2::text IS NULL OR status = $2)"#,
    )
    .bind(needle)
    .bind(status)
    .fetch_one(&s.db)
    .await?;

    #[derive(FromRow, Serialize)]
    struct Row {
        id: Uuid,
        tajuk: String,
        perihal: String,
        kategori: String,
        status: String,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    }
    let rows: Vec<Row> = sqlx::query_as(
        r#"SELECT id, tajuk, perihal, kategori, status, created_at, updated_at
           FROM aduan
           WHERE ($1::text IS NULL OR tajuk ILIKE '%'||$1||'%' OR perihal ILIKE '%'||$1||'%')
             AND ($2::text IS NULL OR status = $2)
           ORDER BY created_at DESC LIMIT $3 OFFSET $4"#,
    )
    .bind(needle)
    .bind(status)
    .bind(pp)
    .bind(offset)
    .fetch_all(&s.db)
    .await?;

    Ok(Json(json!({
        "data": rows, "page": page, "per_page": pp, "total": total,
    })))
}

async fn integ_aduan_create(
    State(s): State<AppState>,
    auth: IntegrationAuth,
    Json(p): Json<IntegAduanCreate>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    auth.require(scopes::ADUAN_TULIS)?;
    let tajuk = p.tajuk.trim();
    let perihal = p.perihal.trim();
    if tajuk.len() < 2 || perihal.len() < 2 {
        return Err(AppError::BadRequest("Tajuk dan perihal wajib.".into()));
    }
    let kategori = p
        .kategori
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("LAIN");

    // created_by: guna pengguna sistem pertama SUPER_ADMIN sebagai pemilik teknikal
    let owner: Option<(Uuid,)> = sqlx::query_as(
        r#"SELECT u.id FROM users u
           JOIN user_roles ur ON ur.user_id = u.id
           WHERE ur.role_kod = 'SUPER_ADMIN'
           ORDER BY u.created_at LIMIT 1"#,
    )
    .fetch_optional(&s.db)
    .await?;
    let Some((owner_id,)) = owner else {
        return Err(AppError::Internal(
            "Tiada SUPER_ADMIN untuk milik aduan integrasi.".into(),
        ));
    };

    let row: (Uuid, String, String, String, DateTime<Utc>) = sqlx::query_as(
        r#"INSERT INTO aduan (tajuk, perihal, kategori, status, created_by)
           VALUES ($1,$2,$3,'BARU',$4)
           RETURNING id, tajuk, kategori, status, created_at"#,
    )
    .bind(tajuk)
    .bind(perihal)
    .bind(kategori)
    .bind(owner_id)
    .fetch_one(&s.db)
    .await?;

    let payload = json!({
        "id": row.0, "tajuk": row.1, "kategori": row.2, "status": row.3,
        "created_at": row.4, "sumber": auth.kod,
    });
    emit_event(&s, events::ADUAN_CREATED, payload.clone());

    Ok((StatusCode::CREATED, Json(payload)))
}

/// Siarkan event ke semua webhook yang subscribe (async, best-effort).
pub fn emit_event(s: &AppState, event: &str, data: Value) {
    let db = s.db.clone();
    let event = event.to_owned();
    let envelope = json!({
        "event": event,
        "at": Utc::now().to_rfc3339(),
        "data": data,
    });
    tokio::spawn(async move {
        if let Err(e) = deliver_webhooks(&db, &event, envelope).await {
            tracing::warn!("webhook deliver gagal ({event}): {e}");
        }
    });
}

async fn deliver_webhooks(db: &sqlx::PgPool, event: &str, envelope: Value) -> Result<(), String> {
    #[derive(FromRow)]
    struct Hook {
        id: Uuid,
        client_id: Uuid,
        url: String,
        secret: Option<String>,
    }
    let hooks: Vec<Hook> = sqlx::query_as(
        r#"SELECT w.id, w.client_id, w.url, w.secret
           FROM integration_webhooks w
           JOIN integration_clients c ON c.id = w.client_id
           WHERE w.is_enabled AND c.is_enabled
             AND $1 = ANY(w.events)"#,
    )
    .bind(event)
    .fetch_all(db)
    .await
    .map_err(|e| e.to_string())?;

    if hooks.is_empty() {
        return Ok(());
    }

    for h in hooks {
        let (ok, code, err) = match webhook_destination(&h.url).await {
            Ok((url, addresses)) => {
                let host = url.host_str().ok_or("Webhook URL tiada host")?;
                let client = reqwest::Client::builder()
                    .timeout(std::time::Duration::from_secs(8))
                    .redirect(reqwest::redirect::Policy::none())
                    .no_proxy()
                    .resolve_to_addrs(host, &addresses)
                    .build()
                    .map_err(|e| e.to_string())?;
                let mut req = client.post(url).json(&envelope);
                if let Some(ref stored) = h.secret {
                    match crate::webhook_crypto::decrypt_secret(stored) {
                        Ok(sec) => {
                            req = req.header("X-Samara-Webhook-Secret", sec);
                        }
                        Err(e) => {
                            tracing::warn!("webhook {} secret decrypt gagal: {e}", h.id);
                        }
                    }
                }
                req = req.header("X-Samara-Event", event);

                match req.send().await {
                    Ok(resp) => {
                        let code = resp.status().as_u16() as i32;
                        let ok = resp.status().is_success();
                        let err = if ok {
                            None
                        } else {
                            Some(format!("HTTP {code}"))
                        };
                        (ok, Some(code), err)
                    }
                    Err(e) => (false, None, Some(e.to_string())),
                }
            }
            Err(e) => (false, None, Some(e)),
        };

        let _ = sqlx::query(
            r#"INSERT INTO integration_webhook_deliveries
                 (webhook_id, client_id, event, payload, status_code, ok, error)
               VALUES ($1,$2,$3,$4,$5,$6,$7)"#,
        )
        .bind(h.id)
        .bind(h.client_id)
        .bind(event)
        .bind(&envelope)
        .bind(code)
        .bind(ok)
        .bind(err)
        .execute(db)
        .await;
    }
    Ok(())
}

async fn webhook_destination(raw: &str) -> Result<(reqwest::Url, Vec<SocketAddr>), String> {
    let url = reqwest::Url::parse(raw.trim()).map_err(|e| e.to_string())?;
    if !url.username().is_empty() || url.password().is_some() || url.fragment().is_some() {
        return Err("Webhook URL mengandungi komponen yang tidak dibenarkan".into());
    }

    let host = url.host_str().ok_or("Webhook URL tiada host")?;
    let port = url
        .port_or_known_default()
        .ok_or("Webhook URL tiada port")?;
    let allow_local_http = !env_flag("SESSION_SECURE")
        && url.scheme() == "http"
        && (host.eq_ignore_ascii_case("localhost")
            || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback()));

    if url.scheme() != "https" && !allow_local_http {
        return Err("Webhook mesti menggunakan HTTPS".into());
    }

    let addresses: Vec<SocketAddr> = lookup_host((host, port))
        .await
        .map_err(|e| e.to_string())?
        .collect();
    if addresses.is_empty() {
        return Err("Webhook host tidak mempunyai alamat DNS".into());
    }

    if allow_local_http {
        if addresses.iter().any(|addr| !addr.ip().is_loopback()) {
            return Err("Webhook localhost tidak menyelesaikan ke loopback".into());
        }
    } else if addresses.iter().any(|addr| !is_public_ip(addr.ip())) {
        return Err("Webhook mesti menuju alamat IP awam".into());
    }

    Ok((url, addresses))
}

fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(a == 0
                || a == 10
                || a == 127
                || a >= 224
                || (a == 100)
                || (a == 169 && b == 254)
                || (a == 172 && (16..=31).contains(&b))
                || (a == 192 && (b == 0 || b == 168 || (b == 88 && c == 99)))
                || (a == 198 && (b == 18 || b == 19 || (b == 51 && c == 100)))
                || (a == 203 && b == 0 && c == 113))
        }
        IpAddr::V6(ip) => {
            let segments = ip.segments();
            segments[0] & 0xe000 == 0x2000
                && !(segments[0] == 0x2001
                    && (segments[1] <= 0x01ff
                        || segments[1] == 0x0002
                        || (segments[1] & 0xfff0) == 0x0020
                        || segments[1] == 0x0db8))
                && segments[0] != 0x2002
                && !(segments[0] == 0x3fff && segments[1] & 0xf000 == 0)
        }
    }
}

#[cfg(test)]
mod webhook_url_tests {
    use super::{is_public_ip, webhook_destination};
    use std::net::IpAddr;

    #[test]
    fn rejects_non_public_webhook_addresses() {
        for address in [
            "127.0.0.1",
            "10.0.0.1",
            "100.64.0.1",
            "169.254.169.254",
            "192.0.2.1",
            "198.18.0.1",
            "2001:db8::1",
            "2001:2::1",
            "2001:20::1",
            "3fff::1",
            "fc00::1",
            "fe80::1",
        ] {
            assert!(
                !is_public_ip(address.parse::<IpAddr>().unwrap()),
                "{address}"
            );
        }
    }

    #[test]
    fn allows_public_webhook_addresses() {
        for address in ["8.8.8.8", "2606:4700:4700::1111"] {
            assert!(
                is_public_ip(address.parse::<IpAddr>().unwrap()),
                "{address}"
            );
        }
    }

    #[tokio::test]
    async fn rejects_unsafe_webhook_urls() {
        for url in [
            "http://example.com",
            "https://user:password@example.com",
            "https://127.0.0.1",
            "file:///etc/passwd",
        ] {
            assert!(webhook_destination(url).await.is_err(), "{url}");
        }
    }
}
