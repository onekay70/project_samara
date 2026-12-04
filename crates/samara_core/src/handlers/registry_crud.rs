//! CRUD bersama untuk modul Module Registry (skema-driven).
//! Satu set handler/router — tiada handler berasingan per modul.

use axum::{
    Json,
    body::Body,
    extract::{Multipart, Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{Html, IntoResponse, Response},
};
use chrono::{Months, NaiveDate, Utc};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sqlx::{PgPool, Postgres, QueryBuilder, Row};
use std::collections::HashMap;
use uuid::Uuid;

use crate::{
    error::AppError,
    middleware::{AuthUser, ClientCtx, PageUser},
    services::{
        crypto::{self, DOMAIN_FIELD},
        csv::safe_cell as csv_cell,
        jabatan_scope::{push_filter_jabatan, push_jabatan_scope},
        letterhead::{self, fail_number, surat_sig, surat_sig_ok, to_public_json},
        log_audit,
        module_registry::{
            FieldSpec, FieldType, ResolvedModule, assert_sod_actor, assert_workflow_transition,
            authorize_lihat, authorize_lulus, authorize_urus, coerce_field_value, fetch_resolved,
            validate_lookup_refs,
        },
        modules, uploads,
        validation::escape_html,
    },
    state::AppState,
};

const PAGE: &str = include_str!("../../templates/registry_crud.html");
const PRINT_PAGE: &str = include_str!("../../templates/registry_print.html");
const LETTER_PAGE: &str = include_str!("../../templates/registry_letter.html");

fn csv_response(filename: &str, body: String) -> Response {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        "text/csv; charset=utf-8".parse().unwrap(),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        format!("attachment; filename=\"{filename}\"")
            .parse()
            .unwrap(),
    );
    (headers, body).into_response()
}

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    pub q: Option<String>,
    #[serde(default = "d_page")]
    pub page: i64,
    #[serde(default = "d_pp")]
    pub per_page: i64,
    /// Penapis jabatan pencipta (Super Admin sahaja).
    pub jabatan: Option<String>,
    /// `true` / `1` → hanya rekod layak lupus (perlu `retention_years`).
    pub lupus: Option<String>,
}

fn d_page() -> i64 {
    1
}
fn d_pp() -> i64 {
    20
}

fn query_flag_true(v: Option<&str>) -> bool {
    matches!(
        v.map(str::trim).map(|s| s.to_ascii_lowercase()).as_deref(),
        Some("1") | Some("true") | Some("ya") | Some("yes")
    )
}

fn retention_years_of(m: &ResolvedModule) -> Option<u16> {
    m.governance.as_ref().and_then(|g| g.retention_years)
}

fn is_layak_lupus(created_at: chrono::DateTime<Utc>, years: u16) -> bool {
    created_at
        .checked_add_months(Months::new(u32::from(years) * 12))
        .is_some_and(|due| due <= Utc::now())
}

async fn load_mod(state: &AppState, kod: &str) -> Result<ResolvedModule, AppError> {
    modules::ensure_enabled(state, kod).await?;
    fetch_resolved(&state.db, kod).await
}

fn authorize_read(user: &AuthUser, m: &ResolvedModule) -> Result<(), AppError> {
    authorize_lihat(&user.permissions, &user.roles, user.is_super(), m)
}

fn authorize_write(user: &AuthUser, m: &ResolvedModule) -> Result<(), AppError> {
    authorize_urus(&user.permissions, &user.roles, user.is_super(), m)
}

/// Penapis layak lupus mengikut `created_at + retention_years`.
fn push_filter_lupus(qb: &mut QueryBuilder<Postgres>, years: u16) {
    qb.push(" AND created_at + (");
    qb.push_bind(format!("{years} years"));
    qb.push(")::interval <= NOW()");
}

fn push_search_needle(
    qb: &mut QueryBuilder<Postgres>,
    searchable: &[&FieldSpec],
    needle: &str,
) {
    if searchable.is_empty() {
        return;
    }
    qb.push(" AND (");
    for (i, f) in searchable.iter().enumerate() {
        if i > 0 {
            qb.push(" OR ");
        }
        match f.field_type {
            FieldType::Text
            | FieldType::Textarea
            | FieldType::Url
            | FieldType::Lookup
            | FieldType::Select
            | FieldType::Integer
            | FieldType::Decimal => {
                qb.push(format!("COALESCE({}::text,'') ILIKE '%' || ", f.name));
                qb.push_bind(needle.to_string());
                qb.push(" || '%'");
            }
            _ => {
                let _ = qb.push("FALSE");
            }
        }
    }
    qb.push(")");
}

async fn enrich_registry_rows(
    db: &PgPool,
    rows: &mut [Value],
    retention_years: Option<u16>,
) -> Result<(), AppError> {
    let mut ids: Vec<Uuid> = Vec::new();
    for row in rows.iter() {
        if let Some(id) = row
            .get("created_by")
            .and_then(|v| v.as_str())
            .and_then(|s| Uuid::parse_str(s).ok())
        {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    let mut jab_map: HashMap<Uuid, Option<String>> = HashMap::new();
    if !ids.is_empty() {
        let fetched: Vec<(Uuid, Option<String>)> = sqlx::query_as(
            "SELECT id, NULLIF(BTRIM(jabatan), '') FROM users WHERE id = ANY($1)",
        )
        .bind(&ids)
        .fetch_all(db)
        .await?;
        for (id, j) in fetched {
            jab_map.insert(id, j);
        }
    }
    for row in rows.iter_mut() {
        let Some(obj) = row.as_object_mut() else {
            continue;
        };
        let cb = obj
            .get("created_by")
            .and_then(|v| v.as_str())
            .and_then(|s| Uuid::parse_str(s).ok());
        let jab = cb.and_then(|id| jab_map.get(&id).cloned()).flatten();
        obj.insert("created_by_jabatan".into(), json!(jab));

        let layak = match (retention_years, obj.get("created_at").and_then(|v| v.as_str())) {
            (Some(y), Some(ts)) => chrono::DateTime::parse_from_rfc3339(ts)
                .ok()
                .map(|dt| is_layak_lupus(dt.with_timezone(&Utc), y))
                .unwrap_or(false),
            _ => false,
        };
        obj.insert("layak_lupus".into(), json!(layak));
    }
    Ok(())
}

fn col_list(fields: &[FieldSpec]) -> String {
    let mut cols = String::from("id");
    for f in fields {
        cols.push_str(", ");
        if f.field_type == FieldType::Decimal {
            // Baca NUMERIC sebagai teks (elak kebergantungan bigdecimal).
            cols.push_str(&format!("{}::text AS {}", f.name, f.name));
        } else {
            cols.push_str(&f.name);
        }
    }
    cols.push_str(", created_by, created_at, updated_at, deleted_at");
    cols
}

fn field_crypto_key(state: &AppState) -> Vec<u8> {
    crypto::field_key_material(state.captcha_secret.as_slice())
}

fn encrypt_sensitive_value(
    state: &AppState,
    f: &FieldSpec,
    val: Value,
) -> Result<Value, AppError> {
    if !f.sensitive {
        return Ok(val);
    }
    let Some(plain) = val.as_str() else {
        return Ok(val);
    };
    if plain.is_empty() || crypto::is_encrypted(plain) {
        return Ok(val);
    }
    let enc = crypto::encrypt(DOMAIN_FIELD, &field_crypto_key(state), plain)?;
    Ok(Value::String(enc))
}

fn decrypt_sensitive_str(state: &AppState, f: &FieldSpec, s: Option<String>) -> Option<String> {
    let s = s?;
    if !f.sensitive || !crypto::is_encrypted(&s) {
        return Some(s);
    }
    match crypto::decrypt(DOMAIN_FIELD, &field_crypto_key(state), &s) {
        Ok(pt) => Some(pt),
        Err(_) => Some(s), // jangan rosakkan paparan jika kunci berbeza
    }
}

fn row_to_json(
    state: &AppState,
    row: &sqlx::postgres::PgRow,
    fields: &[FieldSpec],
) -> Result<Value, AppError> {
    let mut map = Map::new();
    let id: Uuid = row.try_get("id")?;
    map.insert("id".into(), json!(id));
    for f in fields {
        let v = match f.field_type {
            FieldType::Text
            | FieldType::Textarea
            | FieldType::Url
            | FieldType::Lookup
            | FieldType::File
            | FieldType::Select => {
                let s: Option<String> = row.try_get(f.name.as_str())?;
                json!(decrypt_sensitive_str(state, f, s))
            }
            FieldType::Integer => {
                let n: Option<i64> = row.try_get(f.name.as_str())?;
                json!(n)
            }
            FieldType::Decimal => {
                // NUMERIC → string supaya ketepatan kekal
                let s: Option<String> = row.try_get(f.name.as_str())?;
                match s {
                    Some(s) => Value::String(s),
                    None => Value::Null,
                }
            }
            FieldType::Boolean => {
                let b: Option<bool> = row.try_get(f.name.as_str())?;
                json!(b)
            }
            FieldType::Date => {
                let d: Option<NaiveDate> = row.try_get(f.name.as_str())?;
                json!(d.map(|x| x.format("%Y-%m-%d").to_string()))
            }
        };
        map.insert(f.name.clone(), v);
    }
    let created_by: Option<Uuid> = row.try_get("created_by")?;
    let created_at: chrono::DateTime<chrono::Utc> = row.try_get("created_at")?;
    let updated_at: chrono::DateTime<chrono::Utc> = row.try_get("updated_at")?;
    let deleted_at: Option<chrono::DateTime<chrono::Utc>> = row.try_get("deleted_at")?;
    map.insert("created_by".into(), json!(created_by));
    map.insert("created_at".into(), json!(created_at));
    map.insert("updated_at".into(), json!(updated_at));
    map.insert("deleted_at".into(), json!(deleted_at));
    Ok(Value::Object(map))
}

/// Halaman UI generik `/registry/:kod`.
pub async fn page(
    State(s): State<AppState>,
    PageUser(u): PageUser,
    Path(kod): Path<String>,
) -> Result<Html<String>, AppError> {
    let m = load_mod(&s, &kod).await?;
    authorize_read(&u, &m)?;
    let html = PAGE
        .replace("{{APP_NAME}}", &s.app_name)
        .replace("{{MODUL_KOD}}", &m.kod)
        .replace("{{MODUL_NAMA}}", &m.nama);
    Ok(Html(html))
}

/// Halaman cetak `/registry/:kod/cetak`.
pub async fn print_page(
    State(s): State<AppState>,
    PageUser(u): PageUser,
    Path(kod): Path<String>,
) -> Result<Html<String>, AppError> {
    let m = load_mod(&s, &kod).await?;
    authorize_read(&u, &m)?;
    let html = PRINT_PAGE
        .replace("{{APP_NAME}}", &s.app_name)
        .replace("{{MODUL_KOD}}", &m.kod)
        .replace("{{MODUL_NAMA}}", &m.nama);
    Ok(Html(html))
}

#[derive(Debug, Deserialize)]
pub struct LetterQuery {
    /// `print=1` → auto buka dialog cetak/PDF selepas muat.
    pub print: Option<String>,
}

/// Surat rasmi satu rekod `/registry/:kod/surat/:id` (?print=1 untuk mode PDF).
pub async fn letter_page(
    State(s): State<AppState>,
    PageUser(u): PageUser,
    Path((kod, id)): Path<(String, Uuid)>,
    Query(q): Query<LetterQuery>,
) -> Result<Html<String>, AppError> {
    let m = load_mod(&s, &kod).await?;
    authorize_read(&u, &m)?;
    // Skop jabatan — surat hanya untuk rekod yang boleh dibaca
    {
        let mut scope_qb: QueryBuilder<Postgres> = QueryBuilder::new(format!(
            "SELECT 1 FROM {} WHERE id = ",
            m.table_name
        ));
        scope_qb.push_bind(id);
        scope_qb.push(" AND deleted_at IS NULL");
        push_jabatan_scope(&mut scope_qb, &u);
        let hit: Option<(i32,)> = scope_qb
            .build_query_as()
            .fetch_optional(&s.db)
            .await?;
        if hit.is_none() {
            return Err(AppError::NotFound);
        }
    }
    let creator_jab: Option<String> = sqlx::query_scalar(&format!(
        "SELECT NULLIF(BTRIM(u.jabatan), '') FROM {} r LEFT JOIN users u ON u.id = r.created_by WHERE r.id = $1 AND r.deleted_at IS NULL",
        m.table_name
    ))
    .bind(id)
    .fetch_optional(&s.db)
    .await?
    .flatten();
    let lh = letterhead::load_for_jabatan(&s.db, creator_jab.as_deref()).await?;
    let pub_lh = to_public_json(&lh, &s.app_name);
    let org = pub_lh["org_name"].as_str().unwrap_or(&s.app_name);
    let jabatan = pub_lh["jabatan"].as_str().unwrap_or("");
    let alamat = pub_lh["alamat"].as_str().unwrap_or("");
    let sign = pub_lh["sign_label"].as_str().unwrap_or("Disahkan oleh");
    let prefix = pub_lh["rujukan_prefix"].as_str().unwrap_or("SAMARA");
    let fail = fail_number(prefix, &m.kod, id);
    let sig = surat_sig(s.captcha_secret.as_ref(), &fail, id, &m.kod);
    let autoprint = matches!(q.print.as_deref(), Some("1") | Some("true") | Some("yes"));
    let (klas, retensi) = match &m.governance {
        Some(g) => {
            let k = g
                .classification
                .as_ref()
                .filter(|s| !s.is_empty())
                .map(|s| format!("Klasifikasi: {s}"))
                .unwrap_or_default();
            let r = g
                .retention_years
                .map(|y| format!("Tempoh simpan: {y} tahun"))
                .unwrap_or_default();
            (k, r)
        }
        None => (String::new(), String::new()),
    };
    let html = LETTER_PAGE
        .replace("{{APP_NAME}}", &escape_html(&s.app_name))
        .replace("{{MODUL_KOD}}", &escape_html(&m.kod))
        .replace("{{MODUL_NAMA}}", &escape_html(&m.nama))
        .replace("{{REKOD_ID}}", &id.to_string())
        .replace("{{ORG_NAME}}", &escape_html(org))
        .replace("{{JABATAN}}", &escape_html(jabatan))
        .replace("{{ALAMAT}}", &escape_html(alamat))
        .replace("{{SIGN_LABEL}}", &escape_html(sign))
        .replace("{{FAIL_NO}}", &escape_html(&fail))
        .replace("{{SURAT_SIG}}", &escape_html(&sig))
        .replace("{{KLASIFIKASI}}", &escape_html(&klas))
        .replace("{{RETENSI}}", &escape_html(&retensi))
        .replace("{{AUTOPRINT}}", if autoprint { "1" } else { "0" });
    Ok(Html(html))
}

#[derive(Debug, Deserialize)]
pub struct VerifyQuery {
    pub sig: Option<String>,
}

/// GET /api/registry/:kod/surat/:id/verify?sig=…
pub async fn letter_verify(
    State(s): State<AppState>,
    u: AuthUser,
    Path((kod, id)): Path<(String, Uuid)>,
    Query(q): Query<VerifyQuery>,
) -> Result<Json<Value>, AppError> {
    let m = load_mod(&s, &kod).await?;
    authorize_read(&u, &m)?;
    {
        let mut scope_qb: QueryBuilder<Postgres> = QueryBuilder::new(format!(
            "SELECT 1 FROM {} WHERE id = ",
            m.table_name
        ));
        scope_qb.push_bind(id);
        scope_qb.push(" AND deleted_at IS NULL");
        push_jabatan_scope(&mut scope_qb, &u);
        let hit: Option<(i32,)> = scope_qb
            .build_query_as()
            .fetch_optional(&s.db)
            .await?;
        if hit.is_none() {
            return Err(AppError::NotFound);
        }
    }
    let creator_jab: Option<String> = sqlx::query_scalar(&format!(
        "SELECT NULLIF(BTRIM(u.jabatan), '') FROM {} r LEFT JOIN users u ON u.id = r.created_by WHERE r.id = $1 AND r.deleted_at IS NULL",
        m.table_name
    ))
    .bind(id)
    .fetch_optional(&s.db)
    .await?
    .flatten();
    let lh = letterhead::load_for_jabatan(&s.db, creator_jab.as_deref()).await?;
    let prefix = if lh.rujukan_prefix.trim().is_empty() {
        "SAMARA"
    } else {
        lh.rujukan_prefix.trim()
    };
    let fail = fail_number(prefix, &m.kod, id);
    let expect = surat_sig(s.captcha_secret.as_ref(), &fail, id, &m.kod);
    let provided = q.sig.as_deref().unwrap_or("");
    let valid = surat_sig_ok(s.captcha_secret.as_ref(), &fail, id, &m.kod, provided);
    Ok(Json(json!({
        "valid": valid,
        "fail_no": fail,
        "kod": m.kod,
        "id": id,
        "sig": expect,
    })))
}

#[derive(Debug, Deserialize)]
pub struct ExportQuery {
    pub q: Option<String>,
    pub jabatan: Option<String>,
    pub lupus: Option<String>,
}

/// GET /api/registry/:kod/export.csv
pub async fn export_csv(
    State(s): State<AppState>,
    u: AuthUser,
    Path(kod): Path<String>,
    Query(q): Query<ExportQuery>,
) -> Result<Response, AppError> {
    let m = load_mod(&s, &kod).await?;
    authorize_read(&u, &m)?;

    let searchable: Vec<&FieldSpec> = m
        .fields
        .iter()
        .filter(|f| f.searchable && !f.sensitive)
        .collect();
        let needle =
        q.q.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
    let years = retention_years_of(&m);
    let want_lupus = query_flag_true(q.lupus.as_deref());
    if want_lupus && years.is_none() {
        return Err(AppError::BadRequest(
            "Modul tiada governance.retention_years — penapis lupus tidak sah.".into(),
        ));
    }

    let cols = col_list(&m.fields);
    let mut list_qb: QueryBuilder<Postgres> = QueryBuilder::new(format!(
        "SELECT {cols} FROM {} WHERE deleted_at IS NULL",
        m.table_name
    ));
    if let Some(ref n) = needle {
        push_search_needle(&mut list_qb, &searchable, n);
    }
    push_jabatan_scope(&mut list_qb, &u);
    push_filter_jabatan(&mut list_qb, &u, q.jabatan.as_deref());
    if want_lupus {
        if let Some(y) = years {
            push_filter_lupus(&mut list_qb, y);
        }
    }
    list_qb.push(" ORDER BY updated_at DESC LIMIT 5000");

    let rows = list_qb.build().fetch_all(&s.db).await?;
    let mut data = Vec::with_capacity(rows.len());
    for row in &rows {
        data.push(row_to_json(&s, row, &m.fields)?);
    }
    enrich_registry_rows(&s.db, &mut data, years).await?;

    let mut out = String::from("\u{FEFF}"); // BOM Excel
    let mut header = vec!["id".to_string()];
    for f in &m.fields {
        header.push(f.display_label().to_string());
    }
    header.extend([
        "jabatan".into(),
        "layak_lupus".into(),
        "created_at".into(),
        "updated_at".into(),
    ]);
    out.push_str(&header.join(","));
    out.push('\n');

    for v in data {
        let mut cells = Vec::with_capacity(header.len());
        cells.push(csv_cell(v["id"].as_str().unwrap_or("")));
        for f in &m.fields {
            let cell = match v.get(&f.name) {
                None | Some(Value::Null) => String::new(),
                Some(Value::Bool(b)) => {
                    if *b {
                        "Ya".into()
                    } else {
                        "Tidak".into()
                    }
                }
                Some(Value::Number(n)) => n.to_string(),
                Some(Value::String(s)) => s.clone(),
                Some(other) => other.to_string(),
            };
            cells.push(csv_cell(&cell));
        }
        cells.push(csv_cell(
            v["created_by_jabatan"].as_str().unwrap_or(""),
        ));
        cells.push(csv_cell(if v["layak_lupus"].as_bool() == Some(true) {
            "Ya"
        } else {
            "Tidak"
        }));
        cells.push(csv_cell(v["created_at"].as_str().unwrap_or("")));
        cells.push(csv_cell(v["updated_at"].as_str().unwrap_or("")));
        out.push_str(&cells.join(","));
        out.push('\n');
    }

    Ok(csv_response(&format!("{}_export.csv", m.kod), out))
}

/// POST /api/registry/:kod/upload — multipart `field` + `file`.
pub async fn upload_file(
    State(s): State<AppState>,
    u: AuthUser,
    Path(kod): Path<String>,
    mut multipart: Multipart,
) -> Result<Json<Value>, AppError> {
    let m = load_mod(&s, &kod).await?;
    authorize_write(&u, &m)?;

    let mut field_name: Option<String> = None;
    let mut file_name: Option<String> = None;
    let mut bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("multipart rosak: {e}")))?
    {
        let name = field.name().unwrap_or("").to_string();
        if name == "field" {
            field_name = Some(
                field
                    .text()
                    .await
                    .map_err(|e| AppError::BadRequest(format!("field: {e}")))?
                    .trim()
                    .to_string(),
            );
        } else if name == "file" {
            file_name = field
                .file_name()
                .map(|s| s.to_string())
                .filter(|s| !s.is_empty());
            let data = field
                .bytes()
                .await
                .map_err(|e| AppError::BadRequest(format!("fail: {e}")))?;
            bytes = Some(data.to_vec());
        }
    }

    let field_name = field_name
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::BadRequest("medan `field` wajib".into()))?;
    let spec = m
        .fields
        .iter()
        .find(|f| f.name == field_name)
        .ok_or_else(|| AppError::BadRequest(format!("medan `{field_name}` tiada")))?;
    if spec.field_type != FieldType::File {
        return Err(AppError::BadRequest(format!(
            "medan `{field_name}` bukan jenis file"
        )));
    }
    let original = file_name.unwrap_or_else(|| "fail.bin".into());
    let data = bytes.ok_or_else(|| AppError::BadRequest("fail wajib".into()))?;
    let stored = uploads::save_registry_file(&m.kod, &original, &data)
        .await
        .map_err(AppError::BadRequest)?;

    Ok(Json(json!({
        "field": field_name,
        "value": stored,
        "nama": uploads::display_name(&stored),
        "url": format!("/api/registry/{}/fail/{}", m.kod, stored),
    })))
}

/// GET /api/registry/:kod/fail/:nama — muat turun lampiran (auth).
pub async fn download_file(
    State(s): State<AppState>,
    u: AuthUser,
    Path((kod, nama)): Path<(String, String)>,
) -> Result<Response, AppError> {
    let m = load_mod(&s, &kod).await?;
    authorize_read(&u, &m)?;
    uploads::validate_stored_name(&nama).map_err(AppError::BadRequest)?;
    let path = uploads::absolute_path(&m.kod, &nama).map_err(AppError::BadRequest)?;
    let data = tokio::fs::read(&path)
        .await
        .map_err(|_| AppError::NotFound)?;
    let disp = uploads::display_name(&nama);
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!(
            "attachment; filename=\"{}\"",
            disp.replace('"', "")
        ))
        .unwrap_or_else(|_| HeaderValue::from_static("attachment")),
    );
    Ok((StatusCode::OK, headers, Body::from(data)).into_response())
}

/// Meta skema untuk UI (`fields` + nama).
pub async fn meta(
    State(s): State<AppState>,
    u: AuthUser,
    Path(kod): Path<String>,
) -> Result<Json<Value>, AppError> {
    let m = load_mod(&s, &kod).await?;
    authorize_read(&u, &m)?;
    Ok(Json(json!({
        "kod": m.kod,
        "nama": m.nama,
        "table_name": m.table_name,
        "fields": m.fields,
        "workflow": m.workflow,
        "governance": m.governance,
    })))
}

pub async fn list(
    State(s): State<AppState>,
    u: AuthUser,
    Path(kod): Path<String>,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, AppError> {
    let m = load_mod(&s, &kod).await?;
    authorize_read(&u, &m)?;

    let page = q.page.max(1);
    // Cetak senarai minta sehingga 200; had atas kekal sederhana.
    let pp = q.per_page.clamp(1, 200);
    let offset = (page - 1) * pp;
    let needle =
        q.q.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
    let years = retention_years_of(&m);
    let want_lupus = query_flag_true(q.lupus.as_deref());
    if want_lupus && years.is_none() {
        return Err(AppError::BadRequest(
            "Modul tiada governance.retention_years — penapis lupus tidak sah.".into(),
        ));
    }

    let searchable: Vec<&FieldSpec> = m
        .fields
        .iter()
        .filter(|f| f.searchable && !f.sensitive)
        .collect();
        let cols = col_list(&m.fields);

    // COUNT
    let mut count_qb: QueryBuilder<Postgres> = QueryBuilder::new(format!(
        "SELECT COUNT(*) FROM {} WHERE deleted_at IS NULL",
        m.table_name
    ));
    if let Some(ref n) = needle {
        push_search_needle(&mut count_qb, &searchable, n);
    }
    push_jabatan_scope(&mut count_qb, &u);
    push_filter_jabatan(&mut count_qb, &u, q.jabatan.as_deref());
    if want_lupus {
        if let Some(y) = years {
            push_filter_lupus(&mut count_qb, y);
        }
    }
    let (total,): (i64,) = count_qb.build_query_as().fetch_one(&s.db).await?;

    let mut list_qb: QueryBuilder<Postgres> = QueryBuilder::new(format!(
        "SELECT {cols} FROM {} WHERE deleted_at IS NULL",
        m.table_name
    ));
    if let Some(ref n) = needle {
        push_search_needle(&mut list_qb, &searchable, n);
    }
    push_jabatan_scope(&mut list_qb, &u);
    push_filter_jabatan(&mut list_qb, &u, q.jabatan.as_deref());
    if want_lupus {
        if let Some(y) = years {
            push_filter_lupus(&mut list_qb, y);
        }
    }
    list_qb.push(" ORDER BY updated_at DESC LIMIT ");
    list_qb.push_bind(pp);
    list_qb.push(" OFFSET ");
    list_qb.push_bind(offset);

    let rows = list_qb.build().fetch_all(&s.db).await?;
    let mut data = Vec::with_capacity(rows.len());
    for row in &rows {
        data.push(row_to_json(&s, row, &m.fields)?);
    }
    enrich_registry_rows(&s.db, &mut data, years).await?;
    let pages = ((total as f64) / (pp as f64)).ceil() as i64;
    Ok(Json(json!({
        "data": data,
        "page": page,
        "per_page": pp,
        "total": total,
        "total_pages": pages.max(1),
    })))
}

pub async fn get_one(
    State(s): State<AppState>,
    u: AuthUser,
    Path((kod, id)): Path<(String, Uuid)>,
) -> Result<Json<Value>, AppError> {
    let m = load_mod(&s, &kod).await?;
    authorize_read(&u, &m)?;
    let cols = col_list(&m.fields);
    let mut qb: QueryBuilder<Postgres> = QueryBuilder::new(format!(
        "SELECT {cols} FROM {} WHERE id = ",
        m.table_name
    ));
    qb.push_bind(id);
    qb.push(" AND deleted_at IS NULL");
    push_jabatan_scope(&mut qb, &u);
    let row = qb
        .build()
        .fetch_optional(&s.db)
        .await?
        .ok_or(AppError::NotFound)?;
    let mut data = vec![row_to_json(&s, &row, &m.fields)?];
    enrich_registry_rows(&s.db, &mut data, retention_years_of(&m)).await?;
    Ok(Json(data.remove(0)))
}

#[derive(Debug, Deserialize)]
pub struct RetentionPurgeBody {
    #[serde(default)]
    pub dry_run: bool,
    pub confirm: Option<String>,
}

/// GET /api/registry/:kod/retention — pratonton rekod layak lupus (Super).
pub async fn retention_preview(
    State(s): State<AppState>,
    u: AuthUser,
    Path(kod): Path<String>,
) -> Result<Json<Value>, AppError> {
    if !u.is_super() {
        return Err(AppError::Forbidden);
    }
    let m = load_mod(&s, &kod).await?;
    authorize_read(&u, &m)?;
    let years = retention_years_of(&m).ok_or_else(|| {
        AppError::BadRequest("Modul tiada governance.retention_years.".into())
    })?;

    let mut count_qb: QueryBuilder<Postgres> = QueryBuilder::new(format!(
        "SELECT COUNT(*) FROM {} WHERE deleted_at IS NULL",
        m.table_name
    ));
    push_filter_lupus(&mut count_qb, years);
    let (eligible,): (i64,) = count_qb.build_query_as().fetch_one(&s.db).await?;

    let mut sample_qb: QueryBuilder<Postgres> = QueryBuilder::new(format!(
        "SELECT id::text FROM {} WHERE deleted_at IS NULL",
        m.table_name
    ));
    push_filter_lupus(&mut sample_qb, years);
    sample_qb.push(" ORDER BY created_at ASC LIMIT 10");
    let sample: Vec<(String,)> = sample_qb.build_query_as().fetch_all(&s.db).await?;

    Ok(Json(json!({
        "kod": m.kod,
        "retention_years": years,
        "allow_delete": m.governance.as_ref().map(|g| g.allow_delete).unwrap_or(true),
        "eligible": eligible,
        "sample_ids": sample.into_iter().map(|r| r.0).collect::<Vec<_>>(),
    })))
}

/// Laksana lupus retensi (selepas dual-control atau terus).
pub async fn execute_retention_lupus_from_payload(
    s: &AppState,
    u: &AuthUser,
    ctx: &ClientCtx,
    payload: &Value,
) -> Result<Value, AppError> {
    if !u.is_super() {
        return Err(AppError::Forbidden);
    }
    let kod = payload
        .get("kod")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::BadRequest("payload.kod wajib".into()))?;
    let m = load_mod(s, kod).await?;
    authorize_write(u, &m)?;
    let years = retention_years_of(&m).ok_or_else(|| {
        AppError::BadRequest("Modul tiada governance.retention_years.".into())
    })?;

    let mut count_qb: QueryBuilder<Postgres> = QueryBuilder::new(format!(
        "SELECT COUNT(*) FROM {} WHERE deleted_at IS NULL",
        m.table_name
    ));
    push_filter_lupus(&mut count_qb, years);
    let (eligible,): (i64,) = count_qb.build_query_as().fetch_one(&s.db).await?;

    let mut del_qb: QueryBuilder<Postgres> = QueryBuilder::new(format!(
        "UPDATE {} SET deleted_at = NOW(), updated_at = NOW() WHERE deleted_at IS NULL",
        m.table_name
    ));
    push_filter_lupus(&mut del_qb, years);
    let purged = del_qb.build().execute(&s.db).await?.rows_affected();

    log_audit(
        &s.db,
        Some(u.id),
        Some(&u.nama_penuh),
        "RETENTION_PURGE",
        &m.kod,
        Some(&m.table_name),
        Some(&format!("purged={purged}; years={years}")),
        Some(&ctx.ip),
        ctx.ua.as_deref(),
    )
    .await;

    Ok(json!({
        "dry_run": false,
        "eligible": eligible,
        "purged": purged,
        "retention_years": years,
        "kod": kod,
    }))
}

/// POST /api/registry/:kod/retention — dry-run atau soft-delete layak lupus (Super).
/// (Laluan router: GET+POST `/api/registry/:kod/retention`.)
pub async fn retention_purge(
    State(s): State<AppState>,
    u: AuthUser,
    ctx: ClientCtx,
    Path(kod): Path<String>,
    Json(body): Json<RetentionPurgeBody>,
) -> Result<Json<Value>, AppError> {
    if !u.is_super() {
        return Err(AppError::Forbidden);
    }
    let m = load_mod(&s, &kod).await?;
    authorize_write(&u, &m)?;
    let years = retention_years_of(&m).ok_or_else(|| {
        AppError::BadRequest("Modul tiada governance.retention_years.".into())
    })?;

    let mut count_qb: QueryBuilder<Postgres> = QueryBuilder::new(format!(
        "SELECT COUNT(*) FROM {} WHERE deleted_at IS NULL",
        m.table_name
    ));
    push_filter_lupus(&mut count_qb, years);
    let (eligible,): (i64,) = count_qb.build_query_as().fetch_one(&s.db).await?;

    if body.dry_run {
        return Ok(Json(json!({
            "dry_run": true,
            "eligible": eligible,
            "purged": 0,
            "retention_years": years,
        })));
    }

    if body.confirm.as_deref() != Some("LUPUS") {
        return Err(AppError::BadRequest(
            "Sahkan dengan confirm:\"LUPUS\" (atau dry_run:true).".into(),
        ));
    }

    let payload = json!({ "kod": kod });

    if s.dual_control {
        let id = crate::services::dual_control::enqueue(
            &s.db,
            crate::services::dual_control::ACTION_RETENTION_LUPUS,
            payload,
            u.id,
        )
        .await?;
        crate::services::dual_control::notify_supers(
            &s,
            id,
            crate::services::dual_control::ACTION_RETENTION_LUPUS,
            u.id,
        )
        .await;
        log_audit(
            &s.db,
            Some(u.id),
            Some(&u.nama_penuh),
            "DUAL_REQUEST",
            &m.kod,
            Some(&id.to_string()),
            Some("registry.retention_lupus"),
            Some(&ctx.ip),
            ctx.ua.as_deref(),
        )
        .await;
        return Ok(Json(crate::services::dual_control::pending_response(
            id,
            crate::services::dual_control::ACTION_RETENTION_LUPUS,
        )));
    }

    let result = execute_retention_lupus_from_payload(&s, &u, &ctx, &payload).await?;
    Ok(Json(result))
}

pub async fn create(
    State(s): State<AppState>,
    u: AuthUser,
    ctx: ClientCtx,
    Path(kod): Path<String>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, AppError> {
    let m = load_mod(&s, &kod).await?;
    authorize_write(&u, &m)?;
    let mut obj = body
        .as_object()
        .cloned()
        .ok_or_else(|| AppError::BadRequest("body mesti objek JSON".into()))?;

    // Workflow: sentiasa mula pada status awal (elak bypass cipta terus sebagai diluluskan)
    if let Some(ref wf) = m.workflow {
        obj.insert(wf.field.clone(), json!(wf.initial));
    }

    validate_lookup_refs(&s.db, &m.fields, &obj).await?;

    let mut values: Vec<(String, FieldType, Value)> = Vec::new();
    for f in &m.fields {
        let coerced = coerce_field_value(f, obj.get(&f.name))?;
        if coerced.is_null() && !f.required {
            continue;
        }
        let stored = encrypt_sensitive_value(&s, f, coerced)?;
        values.push((f.name.clone(), f.field_type, stored));
    }

    let id = Uuid::new_v4();
    let mut qb: QueryBuilder<Postgres> =
        QueryBuilder::new(format!("INSERT INTO {} (", m.table_name));
    qb.push("id");
    for (name, _, _) in &values {
        qb.push(", ");
        qb.push(name.as_str());
    }
    qb.push(", created_by) VALUES (");
    qb.push_bind(id);
    for (_, ty, val) in &values {
        qb.push(", ");
        push_bind_value(&mut qb, *ty, val)?;
    }
    qb.push(", ");
    qb.push_bind(u.id);
    qb.push(") RETURNING ");
    qb.push(col_list(&m.fields).as_str());

    let row = qb.build().fetch_one(&s.db).await?;
    let out = row_to_json(&s, &row, &m.fields)?;

    log_audit(
        &s.db,
        Some(u.id),
        Some(&u.nama_penuh),
        "CREATE",
        &m.kod,
        Some(&format!("{}/{}", m.table_name, id)),
        Some("Cipta rekod registry"),
        Some(&ctx.ip),
        ctx.ua.as_deref(),
    )
    .await;

    Ok(Json(out))
}

pub async fn update(
    State(s): State<AppState>,
    u: AuthUser,
    ctx: ClientCtx,
    Path((kod, id)): Path<(String, Uuid)>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, AppError> {
    let m = load_mod(&s, &kod).await?;
    authorize_write(&u, &m)?;
    let mut obj = body
        .as_object()
        .cloned()
        .ok_or_else(|| AppError::BadRequest("body mesti objek JSON".into()))?;

    let mut tx = s.db.begin().await?;

    // Skop jabatan: kunci baris dalam skop (atau 404)
    {
        let mut lock_qb: QueryBuilder<Postgres> = QueryBuilder::new(format!(
            "SELECT 1 FROM {} WHERE id = ",
            m.table_name
        ));
        lock_qb.push_bind(id);
        lock_qb.push(" AND deleted_at IS NULL");
        push_jabatan_scope(&mut lock_qb, &u);
        lock_qb.push(" FOR UPDATE");
        let hit: Option<(i32,)> = lock_qb
            .build_query_as()
            .fetch_optional(&mut *tx)
            .await?;
        if hit.is_none() {
            return Err(AppError::NotFound);
        }
    }

    // Workflow + tadbir urus (SoD / lulus) jika medan status diubah
    if let Some(ref wf) = m.workflow {
        if let Some(new_raw) = obj.get(&wf.field) {
            let new_val = coerce_field_value(
                m.fields
                    .iter()
                    .find(|f| f.name == wf.field)
                    .ok_or_else(|| AppError::Internal("medan workflow tiada".into()))?,
                Some(new_raw),
            )?;
            let to = new_val
                .as_str()
                .ok_or_else(|| AppError::BadRequest("status tidak sah".into()))?;
            let sql_cur = format!(
                "SELECT {}, created_by FROM {} WHERE id = $1 AND deleted_at IS NULL",
                wf.field, m.table_name
            );
            let cur: Option<(Option<String>, Option<Uuid>)> = sqlx::query_as(&sql_cur)
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?;
            let (from_opt, created_by) = cur.ok_or(AppError::NotFound)?;
            let from = from_opt.unwrap_or_default();
            assert_workflow_transition(wf, &from, to)?;
            if from != to {
                if let Some(ref gov) = m.governance {
                    if gov.is_approve_status(to) {
                        authorize_lulus(&u.permissions, &u.roles, u.is_super(), &m)?;
                        assert_sod_actor(gov, created_by, u.id)?;
                    }
                }
            }
        }
    }

    // Merge nilai sedia ada untuk semakan lookup hierarki (induk mungkin tidak dihantar)
    let needs_merge = m.fields.iter().any(|f| {
        f.field_type == FieldType::Lookup
            && matches!(f.lookup.as_deref(), Some("bandar" | "daerah" | "mukim"))
            && obj.contains_key(&f.name)
            && f.lookup_parent
                .as_ref()
                .is_some_and(|p| !obj.contains_key(p))
    });
    if needs_merge {
        let cols = col_list(&m.fields);
        let sql = format!(
            "SELECT {cols} FROM {} WHERE id = $1 AND deleted_at IS NULL",
            m.table_name
        );
        let row = sqlx::query(&sql)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(AppError::NotFound)?;
        let cur = row_to_json(&s, &row, &m.fields)?;
        if let Some(cur_obj) = cur.as_object() {
            for f in &m.fields {
                if let Some(parent) = f.lookup_parent.as_deref() {
                    if !obj.contains_key(parent) {
                        if let Some(v) = cur_obj.get(parent) {
                            obj.insert(parent.to_string(), v.clone());
                        }
                    }
                }
            }
        }
    }
    validate_lookup_refs(&s.db, &m.fields, &obj).await?;

    let mut values: Vec<(String, FieldType, Value)> = Vec::new();
    for f in &m.fields {
        if !obj.contains_key(&f.name) {
            continue;
        }
        // Jangan tulis medan induk yang hanya di-merge untuk validasi
        if !body
            .as_object()
            .map(|o| o.contains_key(&f.name))
            .unwrap_or(false)
        {
            continue;
        }
        let coerced = coerce_field_value(f, obj.get(&f.name))?;
        let stored = encrypt_sensitive_value(&s, f, coerced)?;
        values.push((f.name.clone(), f.field_type, stored));
    }
    if values.is_empty() {
        return Err(AppError::BadRequest("tiada medan untuk dikemaskini".into()));
    }

    // Fail lama yang diganti — padam selepas UPDATE berjaya.
    let mut replace_old: Vec<String> = Vec::new();
    let file_updates: Vec<&(String, FieldType, Value)> = values
        .iter()
        .filter(|(_, ty, _)| *ty == FieldType::File)
        .collect();
    if !file_updates.is_empty() {
        let cols = file_updates
            .iter()
            .map(|(n, _, _)| n.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!(
            "SELECT {cols} FROM {} WHERE id = $1 AND deleted_at IS NULL",
            m.table_name
        );
        if let Some(row) = sqlx::query(&sql)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
        {
            for (name, _, new_val) in &file_updates {
                let old: Option<String> = row.try_get(name.as_str()).unwrap_or(None);
                let new_s = new_val.as_str().unwrap_or("");
                if let Some(old_s) = old {
                    if !old_s.is_empty() && old_s != new_s {
                        replace_old.push(old_s);
                    }
                }
            }
        }
    }

    let mut qb: QueryBuilder<Postgres> =
        QueryBuilder::new(format!("UPDATE {} SET updated_at = NOW()", m.table_name));
    for (name, ty, val) in &values {
        qb.push(", ");
        qb.push(name.as_str());
        qb.push(" = ");
        push_bind_value(&mut qb, *ty, val)?;
    }
    qb.push(" WHERE id = ");
    qb.push_bind(id);
    qb.push(" AND deleted_at IS NULL");
    push_jabatan_scope(&mut qb, &u);
    qb.push(" RETURNING ");
    qb.push(col_list(&m.fields).as_str());

    let row = qb
        .build()
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(AppError::NotFound)?;
    let out = row_to_json(&s, &row, &m.fields)?;
    tx.commit().await?;

    for old in replace_old {
        uploads::delete_stored(&m.kod, &old).await;
    }

    log_audit(
        &s.db,
        Some(u.id),
        Some(&u.nama_penuh),
        "UPDATE",
        &m.kod,
        Some(&format!("{}/{}", m.table_name, id)),
        Some("Kemaskini rekod registry"),
        Some(&ctx.ip),
        ctx.ua.as_deref(),
    )
    .await;

    Ok(Json(out))
}

pub async fn soft_delete(
    State(s): State<AppState>,
    u: AuthUser,
    ctx: ClientCtx,
    Path((kod, id)): Path<(String, Uuid)>,
) -> Result<Json<Value>, AppError> {
    let m = load_mod(&s, &kod).await?;
    authorize_write(&u, &m)?;
    if m.governance.as_ref().is_some_and(|g| !g.allow_delete) {
        return Err(AppError::Forbidden);
    }

    // Ambil nilai medan file sebelum soft-delete untuk bersihkan disk.
    let file_fields: Vec<&FieldSpec> = m
        .fields
        .iter()
        .filter(|f| f.field_type == FieldType::File)
        .collect();
    let mut to_delete: Vec<String> = Vec::new();
    if !file_fields.is_empty() {
        let cols = file_fields
            .iter()
            .map(|f| f.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let fetch_sql = format!(
            "SELECT {cols} FROM {} WHERE id = $1 AND deleted_at IS NULL",
            m.table_name
        );
        if let Some(row) = sqlx::query(&fetch_sql)
            .bind(id)
            .fetch_optional(&s.db)
            .await?
        {
            for f in &file_fields {
                if let Ok(Some(name)) = row.try_get::<Option<String>, _>(f.name.as_str()) {
                    if !name.is_empty() {
                        to_delete.push(name);
                    }
                }
            }
        }
    }

    let mut del_qb: QueryBuilder<Postgres> = QueryBuilder::new(format!(
        "UPDATE {} SET deleted_at = NOW(), updated_at = NOW() WHERE id = ",
        m.table_name
    ));
    del_qb.push_bind(id);
    del_qb.push(" AND deleted_at IS NULL");
    push_jabatan_scope(&mut del_qb, &u);
    del_qb.push(" RETURNING id");
    let row = del_qb
        .build()
        .fetch_optional(&s.db)
        .await?
        .ok_or(AppError::NotFound)?;
    let deleted_id: Uuid = row.try_get("id")?;

    for name in to_delete {
        uploads::delete_stored(&m.kod, &name).await;
    }

    log_audit(
        &s.db,
        Some(u.id),
        Some(&u.nama_penuh),
        "DELETE",
        &m.kod,
        Some(&format!("{}/{}", m.table_name, deleted_id)),
        Some("Soft-delete rekod registry"),
        Some(&ctx.ip),
        ctx.ua.as_deref(),
    )
    .await;

    Ok(Json(json!({ "ok": true, "id": deleted_id })))
}

fn push_bind_value(
    qb: &mut QueryBuilder<Postgres>,
    ty: FieldType,
    val: &Value,
) -> Result<(), AppError> {
    if val.is_null() {
        qb.push("NULL");
        // sqlx QueryBuilder needs type for NULL in some cases — use typed nulls
        return Ok(());
    }
    match ty {
        FieldType::Text
        | FieldType::Textarea
        | FieldType::Url
        | FieldType::Lookup
        | FieldType::File
        | FieldType::Select => {
            let s = val
                .as_str()
                .ok_or_else(|| AppError::BadRequest("nilai teks tidak sah".into()))?;
            qb.push_bind(s.to_string());
        }
        FieldType::Integer => {
            let n = val
                .as_i64()
                .ok_or_else(|| AppError::BadRequest("nilai integer tidak sah".into()))?;
            qb.push_bind(n);
        }
        FieldType::Decimal => {
            let s = val
                .as_str()
                .ok_or_else(|| AppError::BadRequest("nilai decimal tidak sah".into()))?;
            qb.push("CAST(");
            qb.push_bind(s.to_string());
            qb.push(" AS NUMERIC)");
        }
        FieldType::Boolean => {
            let b = val
                .as_bool()
                .ok_or_else(|| AppError::BadRequest("nilai boolean tidak sah".into()))?;
            qb.push_bind(b);
        }
        FieldType::Date => {
            let s = val
                .as_str()
                .ok_or_else(|| AppError::BadRequest("nilai date tidak sah".into()))?;
            let d = NaiveDate::parse_from_str(s, "%Y-%m-%d")
                .map_err(|_| AppError::BadRequest("tarikh tidak sah".into()))?;
            qb.push_bind(d);
        }
    }
    Ok(())
}
