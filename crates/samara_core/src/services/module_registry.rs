//! Module Registry: spek medan JSON, validasi, DDL generator, dan baca runtime.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::error::AppError;

/// Jenis medan v1.2 (Fasa I: label + file).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldType {
    Text,
    Textarea,
    Url,
    Lookup,
    File,
    Integer,
    Decimal,
    Boolean,
    Date,
    Select,
}

impl FieldType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Textarea => "textarea",
            Self::Url => "url",
            Self::Lookup => "lookup",
            Self::File => "file",
            Self::Integer => "integer",
            Self::Decimal => "decimal",
            Self::Boolean => "boolean",
            Self::Date => "date",
            Self::Select => "select",
        }
    }

    pub fn pg_type(self) -> &'static str {
        match self {
            Self::Text
            | Self::Textarea
            | Self::Url
            | Self::Lookup
            | Self::File
            | Self::Select => "TEXT",
            Self::Integer => "BIGINT",
            Self::Decimal => "NUMERIC(18,4)",
            Self::Boolean => "BOOLEAN",
            Self::Date => "DATE",
        }
    }

    pub fn is_text_like(self) -> bool {
        matches!(
            self,
            Self::Text | Self::Textarea | Self::Url | Self::Lookup | Self::Select
        )
    }
}

/// Satu medan dalam spek modul.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldSpec {
    pub name: String,
    #[serde(rename = "type")]
    pub field_type: FieldType,
    /// Label paparan BM (jika tiada, guna `name`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub searchable: bool,
    /// Disulitkan at-rest (`enc:v1:`). Hanya text/textarea; tidak searchable.
    #[serde(default)]
    pub sensitive: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<String>>,
    /// Sumber lookup awam (`negeri` | `bandar`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lookup: Option<String>,
    /// Nama medan induk untuk lookup hierarki (cth. `negeri_kod` untuk `bandar`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lookup_parent: Option<String>,
}

impl FieldSpec {
    pub fn display_label(&self) -> &str {
        self.label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(self.name.as_str())
    }
}

/// Transisi status workflow ringkas.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowTransition {
    pub from: String,
    pub to: Vec<String>,
}

/// Workflow status (medan select + transisi dibenarkan).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowSpec {
    pub field: String,
    pub initial: String,
    #[serde(default)]
    pub transitions: Vec<WorkflowTransition>,
}

fn default_true() -> bool {
    true
}

/// Tadbir urus rekod (Fasa K/L — Gov Gate).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GovernanceSpec {
    /// Separation of duties: pelulus ≠ pencipta rekod.
    #[serde(default)]
    pub sod: bool,
    /// Benarkan soft-delete. `false` = rekod rasmi (larang padam).
    #[serde(default = "default_true")]
    pub allow_delete: bool,
    /// Tempoh simpan (tahun); paparan + penapis/lupus Fasa P.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retention_years: Option<u16>,
    /// Klasifikasi: TERBUKA | TERHAD | SULIT | RAHSIA.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub classification: Option<String>,
    /// Status yang memerlukan `{kod}.lulus` (+ SoD jika aktif).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approve_statuses: Option<Vec<String>>,
}

impl Default for GovernanceSpec {
    fn default() -> Self {
        Self {
            sod: false,
            allow_delete: true,
            retention_years: None,
            classification: None,
            approve_statuses: None,
        }
    }
}

/// Spesifikasi modul untuk scaffolder / katalog.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleJsonSpec {
    pub kod: String,
    pub nama: String,
    #[serde(default)]
    pub keterangan: String,
    #[serde(default = "default_roles")]
    pub roles: Vec<String>,
    #[serde(default = "default_sort")]
    pub sort_order: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menu_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menu_icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menu_group: Option<String>,
    pub fields: Vec<FieldSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<WorkflowSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub governance: Option<GovernanceSpec>,
}

fn default_roles() -> Vec<String> {
    vec!["PEGAWAI".into(), "SUPER_ADMIN".into()]
}

fn default_sort() -> i32 {
    900
}

/// Baris runtime dari DB.
#[derive(Debug, Clone, FromRow)]
pub struct ModuleRegistryRow {
    pub kod: String,
    pub fields: Value,
    pub table_name: String,
    pub config: Value,
    pub updated_at: DateTime<Utc>,
    pub is_enabled: bool,
    pub nama: String,
    pub role_permissions: Vec<String>,
}

/// Registry yang telah di-parse untuk CRUD.
#[derive(Debug, Clone)]
pub struct ResolvedModule {
    pub kod: String,
    pub nama: String,
    pub table_name: String,
    pub fields: Vec<FieldSpec>,
    pub role_permissions: Vec<String>,
    pub is_enabled: bool,
    pub workflow: Option<WorkflowSpec>,
    pub governance: Option<GovernanceSpec>,
}

pub fn table_name_for(kod: &str) -> String {
    format!("mod_{kod}")
}

pub fn is_valid_ident(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() => {}
        _ => return false,
    }
    let rest_ok = chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    rest_ok && s.len() <= 32
}

/// Sahkan spek JSON; pulangkan salinan ternormal.
pub fn validate_spec(mut spec: ModuleJsonSpec) -> Result<ModuleJsonSpec, String> {
    spec.kod = spec.kod.trim().to_ascii_lowercase();
    if !is_valid_ident(&spec.kod) {
        return Err("kod modul mesti [a-z][a-z0-9_]{0,31} (huruf kecil, digit, underscore)".into());
    }
    if is_reserved_kod(&spec.kod) {
        return Err(format!("kod `{}` terpelihara sistem", spec.kod));
    }
    if spec.nama.trim().is_empty() {
        return Err("nama modul wajib".into());
    }
    spec.nama = spec.nama.trim().to_string();
    spec.keterangan = spec.keterangan.trim().to_string();
    if spec.roles.is_empty() {
        return Err("sekurang-kurangnya satu peranan diperlukan".into());
    }
    if spec.fields.is_empty() {
        return Err("sekurang-kurangnya satu medan diperlukan".into());
    }
    if spec.fields.len() > 40 {
        return Err("terlalu banyak medan (maks 40)".into());
    }

    let mut seen = std::collections::HashSet::new();
    for f in &mut spec.fields {
        f.name = f.name.trim().to_ascii_lowercase();
        if !is_valid_ident(&f.name) {
            return Err(format!("nama medan tidak sah: {}", f.name));
        }
        if matches!(
            f.name.as_str(),
            "id" | "created_by" | "created_at" | "updated_at" | "deleted_at"
        ) {
            return Err(format!("nama medan terpelihara: {}", f.name));
        }
        if !seen.insert(f.name.clone()) {
            return Err(format!("nama medan berganda: {}", f.name));
        }
        match f.field_type {
            FieldType::Select => {
                let opts = f.options.get_or_insert_with(Vec::new);
                if opts.is_empty() {
                    return Err(format!("medan select `{}` perlukan options", f.name));
                }
                for o in opts.iter_mut() {
                    *o = o.trim().to_string();
                    if o.is_empty() {
                        return Err(format!("options kosong pada `{}`", f.name));
                    }
                }
                f.lookup = None;
                f.lookup_parent = None;
            }
            FieldType::Lookup => {
                let src = f
                    .lookup
                    .get_or_insert_with(|| "negeri".into())
                    .trim()
                    .to_ascii_lowercase();
                match src.as_str() {
                    "negeri" => {
                        f.lookup_parent = None;
                    }
                    "bandar" | "daerah" | "mukim" => {
                        let parent = f
                            .lookup_parent
                            .get_or_insert_with(String::new)
                            .trim()
                            .to_ascii_lowercase();
                        if parent.is_empty() || !is_valid_ident(&parent) {
                            return Err(format!(
                                "lookup `{}` ({src}) perlukan lookup_parent (cth. medan induk)",
                                f.name
                            ));
                        }
                        f.lookup_parent = Some(parent);
                    }
                    _ => {
                        return Err(format!(
                            "lookup `{}`: sumber `{src}` belum disokong (guna negeri|bandar|daerah|mukim)",
                            f.name
                        ));
                    }
                }
                f.lookup = Some(src);
                f.options = None;
            }
            FieldType::File => {
                f.searchable = false;
                f.sensitive = false;
                f.options = None;
                f.lookup = None;
                f.lookup_parent = None;
            }
            _ => {
                if f.options.as_ref().is_some_and(|o| !o.is_empty()) {
                    return Err(format!(
                        "options hanya untuk select (`{}` ialah {:?})",
                        f.name, f.field_type
                    ));
                }
                f.options = None;
                f.lookup = None;
                f.lookup_parent = None;
            }
        }
        if f.sensitive {
            if !matches!(f.field_type, FieldType::Text | FieldType::Textarea) {
                return Err(format!(
                    "medan sensitif `{}` hanya dibenarkan untuk text/textarea",
                    f.name
                ));
            }
            f.searchable = false;
        }
        if let Some(ref mut lab) = f.label {
            *lab = lab.trim().to_string();
            if lab.is_empty() {
                f.label = None;
            } else if lab.len() > 80 {
                return Err(format!("label `{}` terlalu panjang (max 80)", f.name));
            }
        }
    }

    // Semak lookup_parent merujuk medan yang wujud
    let names: std::collections::HashSet<_> = spec.fields.iter().map(|f| f.name.clone()).collect();
    for f in &spec.fields {
        if let (FieldType::Lookup, Some(parent)) = (f.field_type, f.lookup_parent.as_deref()) {
            if parent == f.name {
                return Err(format!(
                    "lookup_parent `{}` tidak boleh merujuk diri sendiri",
                    f.name
                ));
            }
            if !names.contains(parent) {
                return Err(format!(
                    "lookup_parent `{}` untuk `{}` tiada dalam senarai medan",
                    parent, f.name
                ));
            }
        }
    }

    if let Some(ref mut wf) = spec.workflow {
        wf.field = wf.field.trim().to_ascii_lowercase();
        wf.initial = wf.initial.trim().to_string();
        let Some(status_field) = spec.fields.iter().find(|f| f.name == wf.field) else {
            return Err(format!(
                "workflow.field `{}` tiada dalam senarai medan",
                wf.field
            ));
        };
        if status_field.field_type != FieldType::Select {
            return Err(format!("workflow.field `{}` mesti jenis select", wf.field));
        }
        let opts = status_field.options.as_deref().unwrap_or(&[]);
        if !opts.iter().any(|o| o == &wf.initial) {
            return Err(format!(
                "workflow.initial `{}` bukan dalam options medan `{}`",
                wf.initial, wf.field
            ));
        }
        for t in &mut wf.transitions {
            t.from = t.from.trim().to_string();
            if !opts.iter().any(|o| o == &t.from) {
                return Err(format!("workflow transition from `{}` tidak sah", t.from));
            }
            for to in &mut t.to {
                *to = to.trim().to_string();
                if !opts.iter().any(|o| o == to) {
                    return Err(format!("workflow transition to `{to}` tidak sah"));
                }
            }
        }
    }

    if let Some(ref mut gov) = spec.governance {
        if let Some(y) = gov.retention_years {
            if !(1..=99).contains(&y) {
                return Err("governance.retention_years mesti 1–99".into());
            }
        }
        if let Some(ref mut c) = gov.classification {
            *c = c.trim().to_ascii_uppercase();
            if c.is_empty() {
                gov.classification = None;
            } else if !matches!(
                c.as_str(),
                "TERBUKA" | "TERHAD" | "SULIT" | "RAHSIA"
            ) {
                return Err(
                    "governance.classification: guna TERBUKA|TERHAD|SULIT|RAHSIA".into(),
                );
            }
        }
        if let Some(ref mut statuses) = gov.approve_statuses {
            for s in statuses.iter_mut() {
                *s = s.trim().to_string();
            }
            statuses.retain(|s| !s.is_empty());
            if statuses.is_empty() {
                gov.approve_statuses = None;
            }
        }
        if !gov.sod
            && gov.allow_delete
            && gov.retention_years.is_none()
            && gov.classification.is_none()
            && gov.approve_statuses.is_none()
        {
            spec.governance = None;
        }
    }

    if spec.menu_title.as_ref().is_none_or(|t| t.trim().is_empty()) {
        spec.menu_title = Some(spec.nama.clone());
    }
    Ok(spec)
}

pub fn parse_fields_json(v: &Value) -> Result<Vec<FieldSpec>, AppError> {
    let fields: Vec<FieldSpec> = serde_json::from_value(v.clone())
        .map_err(|e| AppError::Internal(format!("fields module_registry rosak: {e}")))?;
    // Validasi ringan runtime
    for f in &fields {
        if !is_valid_ident(&f.name) {
            return Err(AppError::Internal(format!(
                "nama medan registry tidak sah: {}",
                f.name
            )));
        }
    }
    Ok(fields)
}

/// Jana SQL migrasi app (additive) untuk satu spek.
pub fn generate_migration_sql(spec: &ModuleJsonSpec) -> Result<String, String> {
    let spec = validate_spec(spec.clone())?;
    let table = table_name_for(&spec.kod);
    let mut cols = String::new();
    for f in &spec.fields {
        let null = if f.required { " NOT NULL" } else { "" };
        cols.push_str(&format!(
            "    {} {}{},\n",
            f.name,
            f.field_type.pg_type(),
            null
        ));
    }

    let fields_json =
        serde_json::to_string(&spec.fields).map_err(|e| format!("serialize fields: {e}"))?;
    let config_json = serde_json::to_string(&json!({
        "workflow": spec.workflow,
        "governance": spec.governance,
    }))
    .map_err(|e| format!("serialize config: {e}"))?;

    let roles_sql = spec
        .roles
        .iter()
        .map(|r| format!("'{}'", r.replace('\'', "''")))
        .collect::<Vec<_>>()
        .join(",");

    let menu_title = spec
        .menu_title
        .clone()
        .unwrap_or_else(|| spec.nama.clone())
        .replace('\'', "''");
    let menu_icon = spec
        .menu_icon
        .clone()
        .unwrap_or_else(|| "📋".into())
        .replace('\'', "''");
    let menu_url = format!("/registry/{}", spec.kod);
    let nama = spec.nama.replace('\'', "''");
    let keterangan = spec.keterangan.replace('\'', "''");
    let kod = &spec.kod;

    let parent_sql = if let Some(ref g) = spec.menu_group {
        let g = g.replace('\'', "''");
        format!("(SELECT id FROM sys_menus WHERE url = '/__menu__/{g}' LIMIT 1)")
    } else {
        "NULL".into()
    };

    Ok(format!(
        r#"-- Generated by samara-cli scaffold from-json — modul `{kod}`
-- Jangan edit medan secara manual tanpa kemaskini module_registry.fields.

CREATE TABLE IF NOT EXISTS {table} (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
{cols}    created_by  UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at  TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_{table}_updated
    ON {table} (updated_at DESC)
    WHERE deleted_at IS NULL;

INSERT INTO app_modules
    (kod, nama, keterangan, sort_order, menu_title, menu_url, menu_icon,
     role_permissions, is_enabled, updated_at)
VALUES
    ('{kod}', '{nama}', '{keterangan}', {sort}, '{menu_title}', '{menu_url}', '{menu_icon}',
     ARRAY[{roles_sql}]::text[], TRUE, NOW())
ON CONFLICT (kod) DO UPDATE SET
    nama             = EXCLUDED.nama,
    keterangan       = EXCLUDED.keterangan,
    sort_order       = EXCLUDED.sort_order,
    menu_title       = EXCLUDED.menu_title,
    menu_url         = EXCLUDED.menu_url,
    menu_icon        = EXCLUDED.menu_icon,
    role_permissions = EXCLUDED.role_permissions,
    updated_at       = NOW();

INSERT INTO module_registry (kod, fields, table_name, config, updated_at)
VALUES (
    '{kod}',
    $samara_fields${fields_json}$samara_fields$::jsonb,
    '{table}',
    $samara_cfg${config_json}$samara_cfg$::jsonb,
    NOW()
)
ON CONFLICT (kod) DO UPDATE SET
    fields     = EXCLUDED.fields,
    table_name = EXCLUDED.table_name,
    config     = EXCLUDED.config,
    updated_at = NOW();

INSERT INTO sys_menus (title, url, icon, parent_id, role_permissions, sort_order, is_active)
SELECT '{menu_title}', '{menu_url}', '{menu_icon}', {parent_sql},
       ARRAY[{roles_sql}]::text[], {sort}, TRUE
WHERE NOT EXISTS (SELECT 1 FROM sys_menus WHERE url = '{menu_url}');

UPDATE sys_menus SET
    title = '{menu_title}',
    icon = '{menu_icon}',
    parent_id = {parent_sql},
    role_permissions = ARRAY[{roles_sql}]::text[],
    sort_order = {sort},
    is_active = TRUE
WHERE url = '{menu_url}';

-- Kebenaran CRUD registry (lihat = baca, urus = tulis)
UPDATE roles SET kebenaran = array_append(kebenaran, '{kod}.lihat')
WHERE kod = ANY(ARRAY[{roles_sql}]::text[])
  AND NOT ('{kod}.lihat' = ANY(kebenaran));

UPDATE roles SET kebenaran = array_append(kebenaran, '{kod}.urus')
WHERE kod = ANY(ARRAY[{roles_sql}]::text[])
  AND NOT ('{kod}.urus' = ANY(kebenaran));

-- {kod}.lulus TIDAK diberi automatik — berikan kepada peranan pelulus sahaja (Super Admin / Roles).
"#,
        sort = spec.sort_order,
    ))
}

/// Kod terpelihara — tidak boleh didaftarkan sebagai modul registry.
pub fn is_reserved_kod(kod: &str) -> bool {
    matches!(
        kod,
        "admin"
            | "auth"
            | "users"
            | "system"
            | "mail"
            | "audit"
            | "modules"
            | "registry"
            | "portal"
            | "health"
            | "static"
            | "api"
            | "docs"
            | "login"
            | "daftar"
    )
}

pub fn perm_lihat(kod: &str) -> String {
    format!("{kod}.lihat")
}

pub fn perm_urus(kod: &str) -> String {
    format!("{kod}.urus")
}

pub fn perm_lulus(kod: &str) -> String {
    format!("{kod}.lulus")
}

const DEFAULT_APPROVE_STATUSES: &[&str] = &["DILULUSKAN", "DILULUS", "LULUS", "APPROVED"];

impl GovernanceSpec {
    pub fn is_approve_status(&self, status: &str) -> bool {
        if let Some(ref list) = self.approve_statuses {
            return list.iter().any(|s| s == status);
        }
        DEFAULT_APPROVE_STATUSES.contains(&status)
    }
}

/// Pecahan OpenAPI untuk CRUD registry generik (+ tag).
pub fn generate_openapi_fragment(specs: &[ModuleJsonSpec]) -> Value {
    let mut paths = serde_json::Map::new();
    // Generic CRUD paths (parameterized)
    paths.insert(
        "/api/registry/{kod}".into(),
        json!({
            "get": {
                "tags": ["Registry"],
                "summary": "Senarai rekod modul registry (carian + paginasi)",
                "security": [{"CookieAuth": []}],
                "parameters": [
                    {"name": "kod", "in": "path", "required": true, "schema": {"type": "string"}},
                    {"name": "q", "in": "query", "schema": {"type": "string"}},
                    {"name": "page", "in": "query", "schema": {"type": "integer", "default": 1}},
                    {"name": "per_page", "in": "query", "schema": {"type": "integer", "default": 20}}
                ],
                "responses": {"200": {"description": "OK"}, "403": {"description": "Forbidden"}}
            },
            "post": {
                "tags": ["Registry"],
                "summary": "Cipta rekod",
                "security": [{"CookieAuth": []}],
                "parameters": [
                    {"name": "kod", "in": "path", "required": true, "schema": {"type": "string"}}
                ],
                "responses": {"200": {"description": "OK"}, "400": {"description": "Bad request"}}
            }
        }),
    );
    paths.insert(
        "/api/registry/{kod}/{id}".into(),
        json!({
            "get": {
                "tags": ["Registry"],
                "summary": "Baca satu rekod",
                "security": [{"CookieAuth": []}],
                "parameters": [
                    {"name": "kod", "in": "path", "required": true, "schema": {"type": "string"}},
                    {"name": "id", "in": "path", "required": true, "schema": {"type": "string", "format": "uuid"}}
                ],
                "responses": {"200": {"description": "OK"}, "404": {"description": "Not found"}}
            },
            "patch": {
                "tags": ["Registry"],
                "summary": "Kemaskini rekod",
                "security": [{"CookieAuth": []}],
                "parameters": [
                    {"name": "kod", "in": "path", "required": true, "schema": {"type": "string"}},
                    {"name": "id", "in": "path", "required": true, "schema": {"type": "string", "format": "uuid"}}
                ],
                "responses": {"200": {"description": "OK"}}
            },
            "delete": {
                "tags": ["Registry"],
                "summary": "Soft-delete rekod",
                "security": [{"CookieAuth": []}],
                "parameters": [
                    {"name": "kod", "in": "path", "required": true, "schema": {"type": "string"}},
                    {"name": "id", "in": "path", "required": true, "schema": {"type": "string", "format": "uuid"}}
                ],
                "responses": {"200": {"description": "OK"}}
            }
        }),
    );

    let modules: Vec<Value> = specs
        .iter()
        .map(|s| {
            json!({
                "kod": s.kod,
                "nama": s.nama,
                "fields": s.fields,
            })
        })
        .collect();

    json!({
        "openapi": "3.0.3",
        "info": {
            "title": "SAMARA Registry CRUD",
            "version": "0.1.0",
            "description": "CRUD bersama untuk modul dijana (module_registry)."
        },
        "tags": [{
            "name": "Registry",
            "description": "Modul skema-driven (shared handler)"
        }],
        "paths": paths,
        "x-samara-registry-modules": modules
    })
}

pub async fn fetch_resolved(db: &PgPool, kod: &str) -> Result<ResolvedModule, AppError> {
    if !is_valid_ident(kod) {
        return Err(AppError::BadRequest("kod modul tidak sah".into()));
    }
    let row: Option<ModuleRegistryRow> = sqlx::query_as(
        r#"SELECT r.kod, r.fields, r.table_name, r.config, r.updated_at,
                  m.is_enabled, m.nama, m.role_permissions
           FROM module_registry r
           JOIN app_modules m ON m.kod = r.kod
           WHERE r.kod = $1"#,
    )
    .bind(kod)
    .fetch_optional(db)
    .await?;

    let Some(row) = row else {
        return Err(AppError::NotFound);
    };
    if !row.is_enabled {
        return Err(AppError::NotFound);
    }
    let expected = table_name_for(&row.kod);
    if row.table_name != expected {
        return Err(AppError::Internal(format!(
            "table_name registry tidak sepadan: {} vs {expected}",
            row.table_name
        )));
    }
    let fields = parse_fields_json(&row.fields)?;
    let workflow = parse_workflow_config(&row.config)?;
    let governance = parse_governance_config(&row.config)?;
    Ok(ResolvedModule {
        kod: row.kod,
        nama: row.nama,
        table_name: row.table_name,
        fields,
        role_permissions: row.role_permissions,
        is_enabled: row.is_enabled,
        workflow,
        governance,
    })
}

fn parse_workflow_config(config: &Value) -> Result<Option<WorkflowSpec>, AppError> {
    match config.get("workflow") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let wf: WorkflowSpec = serde_json::from_value(v.clone())
                .map_err(|e| AppError::Internal(format!("config.workflow rosak: {e}")))?;
            Ok(Some(wf))
        }
    }
}

fn parse_governance_config(config: &Value) -> Result<Option<GovernanceSpec>, AppError> {
    match config.get("governance") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let g: GovernanceSpec = serde_json::from_value(v.clone())
                .map_err(|e| AppError::Internal(format!("config.governance rosak: {e}")))?;
            Ok(Some(g))
        }
    }
}

/// Kelulusan: `{kod}.lulus` sahaja (`*` / super OK). `{kod}.urus` tidak menggantikan.
pub fn authorize_lulus(
    permissions: &[String],
    _user_roles: &[String],
    is_super: bool,
    m: &ResolvedModule,
) -> Result<(), AppError> {
    if is_super || permissions.iter().any(|p| p == "*") {
        return Ok(());
    }
    let lulus = perm_lulus(&m.kod);
    if permissions.iter().any(|p| p == &lulus) {
        return Ok(());
    }
    Err(AppError::Forbidden)
}

/// SoD: pelulus tidak boleh sama dengan pencipta rekod.
pub fn assert_sod_actor(
    gov: &GovernanceSpec,
    created_by: Option<Uuid>,
    actor_id: Uuid,
) -> Result<(), AppError> {
    if !gov.sod {
        return Ok(());
    }
    if created_by == Some(actor_id) {
        return Err(AppError::BadRequest(
            "Pemisahan tugas (SoD): pencipta rekod tidak boleh meluluskan sendiri.".into(),
        ));
    }
    Ok(())
}

/// Semak transisi status workflow dibenarkan.
pub fn assert_workflow_transition(wf: &WorkflowSpec, from: &str, to: &str) -> Result<(), AppError> {
    if from == to {
        return Ok(());
    }
    let allowed = wf
        .transitions
        .iter()
        .find(|t| t.from == from)
        .map(|t| t.to.as_slice())
        .unwrap_or(&[]);
    if allowed.iter().any(|x| x == to) {
        return Ok(());
    }
    Err(AppError::BadRequest(format!(
        "Transisi status `{from}` → `{to}` tidak dibenarkan oleh workflow."
    )))
}

/// Semak pengguna dibenarkan untuk modul registry (peranan atau super).
pub fn authorize_roles(
    user_roles: &[String],
    is_super: bool,
    allowed: &[String],
) -> Result<(), AppError> {
    if is_super {
        return Ok(());
    }
    if allowed.iter().any(|a| user_roles.iter().any(|r| r == a)) {
        return Ok(());
    }
    Err(AppError::Forbidden)
}

/// Semak klasifikasi rekod modul (melebihi label surat).
/// - TERBUKA: semua yang lulus RBAC modul
/// - TERHAD: bukan Pengguna Luaran sahaja
/// - SULIT: perlu `admin.akses` (atau Super)
/// - RAHSIA: Super (`*`) sahaja
pub fn assert_classification_access(
    permissions: &[String],
    user_roles: &[String],
    is_super: bool,
    classification: Option<&str>,
) -> Result<(), AppError> {
    let Some(c) = classification.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(());
    };
    if is_super || permissions.iter().any(|p| p == "*") {
        return Ok(());
    }
    match c {
        "TERBUKA" => Ok(()),
        "TERHAD" => {
            let luaran_only = user_roles.iter().any(|r| r == "PENGGUNA_LUARAN")
                && !user_roles
                    .iter()
                    .any(|r| r == "PEGAWAI" || r == "SUPER_ADMIN")
                && !permissions.iter().any(|p| p == crate::models::perms::ADMIN_AKSES);
            if luaran_only {
                Err(AppError::Forbidden)
            } else {
                Ok(())
            }
        }
        "SULIT" => {
            if permissions
                .iter()
                .any(|p| p == crate::models::perms::ADMIN_AKSES)
            {
                Ok(())
            } else {
                Err(AppError::Forbidden)
            }
        }
        "RAHSIA" => Err(AppError::Forbidden),
        _ => Ok(()),
    }
}

fn gov_classification(m: &ResolvedModule) -> Option<&str> {
    m.governance
        .as_ref()
        .and_then(|g| g.classification.as_deref())
}

/// Baca: `{kod}.lihat` / `{kod}.urus`, atau legacy role gate (modul lama).
pub fn authorize_lihat(
    permissions: &[String],
    user_roles: &[String],
    is_super: bool,
    m: &ResolvedModule,
) -> Result<(), AppError> {
    if is_super || permissions.iter().any(|p| p == "*") {
        return Ok(());
    }
    let lihat = perm_lihat(&m.kod);
    let urus = perm_urus(&m.kod);
    if permissions.iter().any(|p| p == &lihat || p == &urus) {
        return assert_classification_access(
            permissions,
            user_roles,
            is_super,
            gov_classification(m),
        );
    }
    // Legacy: tiada kebenaran spesifik pada pengguna → ikut senarai peranan modul
    authorize_roles(user_roles, false, &m.role_permissions)?;
    assert_classification_access(permissions, user_roles, is_super, gov_classification(m))
}

/// Tulis: `{kod}.urus`. Jika pengguna sudah ada `{kod}.lihat` tetapi tiada urus → FORBIDDEN
/// (jangan fall back ke role gate). Legacy role gate hanya jika tiada kedua-dua kebenaran.
pub fn authorize_urus(
    permissions: &[String],
    user_roles: &[String],
    is_super: bool,
    m: &ResolvedModule,
) -> Result<(), AppError> {
    if is_super || permissions.iter().any(|p| p == "*") {
        return Ok(());
    }
    let lihat = perm_lihat(&m.kod);
    let urus = perm_urus(&m.kod);
    if permissions.iter().any(|p| p == &urus) {
        return assert_classification_access(
            permissions,
            user_roles,
            is_super,
            gov_classification(m),
        );
    }
    let has_mod_perm = permissions.iter().any(|p| p == &lihat || p == &urus);
    if has_mod_perm {
        return Err(AppError::Forbidden);
    }
    authorize_roles(user_roles, false, &m.role_permissions)?;
    assert_classification_access(permissions, user_roles, is_super, gov_classification(m))
}

/// Sahkan nilai lookup hierarki sepadan dengan induk (bandar/daerah/mukim).
pub async fn validate_lookup_refs(
    db: &PgPool,
    fields: &[FieldSpec],
    obj: &serde_json::Map<String, Value>,
) -> Result<(), AppError> {
    for f in fields {
        if f.field_type != FieldType::Lookup {
            continue;
        }
        let Some(src) = f.lookup.as_deref() else {
            continue;
        };
        if matches!(src, "negeri" | "") {
            continue;
        }
        let Some(parent_name) = f.lookup_parent.as_deref() else {
            continue;
        };
        let child = match obj.get(&f.name) {
            None | Some(Value::Null) => continue,
            Some(Value::String(s)) if s.trim().is_empty() => continue,
            Some(Value::String(s)) => s.trim().to_string(),
            Some(other) => other.to_string(),
        };
        let parent = match obj.get(parent_name) {
            Some(Value::String(s)) if !s.trim().is_empty() => s.trim().to_string(),
            _ => {
                return Err(AppError::BadRequest(format!(
                    "medan `{parent_name}` (induk) wajib sebelum `{}`",
                    f.name
                )));
            }
        };
        let ok: Option<(String,)> = match src {
            "bandar" => {
                sqlx::query_as(
                    "SELECT kod FROM ref_bandar WHERE kod = $1 AND negeri_kod = $2 AND is_active = TRUE",
                )
                .bind(&child)
                .bind(&parent)
                .fetch_optional(db)
                .await?
            }
            "daerah" => {
                sqlx::query_as(
                    "SELECT kod FROM ref_daerah WHERE kod = $1 AND bandar_kod = $2 AND is_active = TRUE",
                )
                .bind(&child)
                .bind(&parent)
                .fetch_optional(db)
                .await?
            }
            "mukim" => {
                sqlx::query_as(
                    "SELECT kod FROM ref_mukim WHERE kod = $1 AND daerah_kod = $2 AND is_active = TRUE",
                )
                .bind(&child)
                .bind(&parent)
                .fetch_optional(db)
                .await?
            }
            _ => None,
        };
        if ok.is_none() {
            return Err(AppError::BadRequest(format!(
                "{src} `{child}` bukan di bawah induk `{parent}` / tidak aktif"
            )));
        }
    }
    Ok(())
}

/// Checklist post-scaffold untuk modul registry (ujian smoke DB).
pub async fn post_scaffold_checklist(db: &PgPool, kod: &str) -> Value {
    let table = table_name_for(kod);
    let mut items = Vec::new();

    let app_ok: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM app_modules WHERE kod = $1 AND is_enabled)",
    )
    .bind(kod)
    .fetch_one(db)
    .await
    .unwrap_or(false);
    items.push(json!({ "id": "app_modules", "ok": app_ok, "label": "app_modules aktif" }));

    let reg_ok: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM module_registry WHERE kod = $1)")
            .bind(kod)
            .fetch_one(db)
            .await
            .unwrap_or(false);
    items.push(json!({ "id": "module_registry", "ok": reg_ok, "label": "module_registry.fields" }));

    let table_ok: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM information_schema.tables WHERE table_schema='public' AND table_name=$1)",
    )
    .bind(&table)
    .fetch_one(db)
    .await
    .unwrap_or(false);
    items.push(json!({ "id": "table", "ok": table_ok, "label": format!("jadual {table}") }));

    let menu_url = format!("/registry/{kod}");
    let menu_ok: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM sys_menus WHERE url = $1 AND is_active)")
            .bind(&menu_url)
            .fetch_one(db)
            .await
            .unwrap_or(false);
    items.push(json!({ "id": "menu", "ok": menu_ok, "label": format!("menu {menu_url}") }));

    let lihat = perm_lihat(kod);
    let urus = perm_urus(kod);
    let lulus = perm_lulus(kod);
    let perm_ok: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM roles WHERE $1 = ANY(kebenaran) AND $2 = ANY(kebenaran))",
    )
    .bind(&lihat)
    .bind(&urus)
    .fetch_one(db)
    .await
    .unwrap_or(false);
    items.push(json!({
        "id": "perms",
        "ok": perm_ok,
        "label": format!("kebenaran {lihat} + {urus}")
    }));
    let lulus_ok: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM roles WHERE $1 = ANY(kebenaran))",
    )
    .bind(&lulus)
    .fetch_one(db)
    .await
    .unwrap_or(false);
    items.push(json!({
        "id": "perm_lulus",
        "ok": lulus_ok,
        "advisory": true,
        "label": format!(
            "kebenaran {lulus} (berikan kepada peranan pelulus — tidak auto)"
        )
    }));

    let print_url = format!("/registry/{kod}/cetak");
    let export_url = format!("/api/registry/{kod}/export.csv");
    items.push(json!({
        "id": "print_url",
        "ok": true,
        "label": format!("halaman cetak {print_url}"),
        "url": print_url
    }));
    items.push(json!({
        "id": "export_csv",
        "ok": true,
        "label": format!("eksport CSV {export_url}"),
        "url": export_url
    }));
    items.push(json!({
        "id": "ui_url",
        "ok": true,
        "label": format!("UI CRUD {menu_url}"),
        "url": menu_url
    }));

    let all_ok = items.iter().all(|i| {
        i["advisory"].as_bool().unwrap_or(false) || i["ok"].as_bool().unwrap_or(false)
    });
    json!({ "kod": kod, "ok": all_ok, "items": items })
}

/// Ekstrak & sahkan nilai medan dari JSON body.
pub fn coerce_field_value(field: &FieldSpec, raw: Option<&Value>) -> Result<Value, AppError> {
    match raw {
        None | Some(Value::Null) => {
            if field.required {
                return Err(AppError::BadRequest(format!(
                    "medan `{}` wajib",
                    field.name
                )));
            }
            Ok(Value::Null)
        }
        Some(v) => match field.field_type {
            FieldType::Text | FieldType::Textarea => {
                let s = match v {
                    Value::String(s) => s.trim().to_string(),
                    other => other.to_string(),
                };
                if field.required && s.is_empty() {
                    return Err(AppError::BadRequest(format!(
                        "medan `{}` wajib",
                        field.name
                    )));
                }
                Ok(Value::String(s))
            }
            FieldType::Url => {
                let s = match v {
                    Value::String(s) => s.trim().to_string(),
                    other => other.to_string(),
                };
                if s.is_empty() {
                    if field.required {
                        return Err(AppError::BadRequest(format!(
                            "medan `{}` wajib",
                            field.name
                        )));
                    }
                    return Ok(Value::Null);
                }
                let allow_local = !crate::app::env_flag("SESSION_SECURE");
                let cleaned = crate::services::validation::validate_public_url(&s, allow_local)?;
                Ok(Value::String(cleaned))
            }
            FieldType::File => {
                let s = match v {
                    Value::String(s) => s.trim().to_string(),
                    other => other.to_string(),
                };
                if s.is_empty() {
                    if field.required {
                        return Err(AppError::BadRequest(format!(
                            "medan `{}` wajib",
                            field.name
                        )));
                    }
                    return Ok(Value::Null);
                }
                crate::services::uploads::validate_stored_name(&s).map_err(AppError::BadRequest)?;
                Ok(Value::String(s))
            }
            FieldType::Lookup => {
                let s = match v {
                    Value::String(s) => s.trim().to_string(),
                    other => other.to_string(),
                };
                if field.required && s.is_empty() {
                    return Err(AppError::BadRequest(format!(
                        "medan `{}` wajib",
                        field.name
                    )));
                }
                if s.is_empty() {
                    return Ok(Value::Null);
                }
                if s.len() > 32 || s.contains(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
                    return Err(AppError::BadRequest(format!(
                        "kod lookup `{}` tidak sah",
                        field.name
                    )));
                }
                Ok(Value::String(s))
            }
            FieldType::Select => {
                let s = v
                    .as_str()
                    .ok_or_else(|| {
                        AppError::BadRequest(format!("medan `{}` mesti teks", field.name))
                    })?
                    .trim()
                    .to_string();
                let opts = field.options.as_deref().unwrap_or(&[]);
                if !opts.iter().any(|o| o == &s) {
                    return Err(AppError::BadRequest(format!(
                        "nilai `{}` tidak dalam options untuk `{}`",
                        s, field.name
                    )));
                }
                Ok(Value::String(s))
            }
            FieldType::Integer => {
                let n = match v {
                    Value::Number(n) => n.as_i64().ok_or_else(|| {
                        AppError::BadRequest(format!("`{}` bukan integer", field.name))
                    })?,
                    Value::String(s) => s.trim().parse::<i64>().map_err(|_| {
                        AppError::BadRequest(format!("`{}` bukan integer", field.name))
                    })?,
                    _ => {
                        return Err(AppError::BadRequest(format!(
                            "`{}` bukan integer",
                            field.name
                        )));
                    }
                };
                Ok(json!(n))
            }
            FieldType::Decimal => {
                let s = match v {
                    Value::Number(n) => n.to_string(),
                    Value::String(s) => s.trim().to_string(),
                    _ => {
                        return Err(AppError::BadRequest(format!(
                            "`{}` bukan decimal",
                            field.name
                        )));
                    }
                };
                if s.parse::<f64>().is_err() {
                    return Err(AppError::BadRequest(format!(
                        "`{}` bukan decimal",
                        field.name
                    )));
                }
                Ok(Value::String(s))
            }
            FieldType::Boolean => {
                let b = match v {
                    Value::Bool(b) => *b,
                    Value::String(s) => matches!(
                        s.trim().to_ascii_lowercase().as_str(),
                        "1" | "true" | "ya" | "yes"
                    ),
                    Value::Number(n) => n.as_i64() == Some(1),
                    _ => {
                        return Err(AppError::BadRequest(format!(
                            "`{}` bukan boolean",
                            field.name
                        )));
                    }
                };
                Ok(Value::Bool(b))
            }
            FieldType::Date => {
                let s = v
                    .as_str()
                    .ok_or_else(|| {
                        AppError::BadRequest(format!("`{}` mesti tarikh YYYY-MM-DD", field.name))
                    })?
                    .trim();
                chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| {
                    AppError::BadRequest(format!("`{}` mesti tarikh YYYY-MM-DD", field.name))
                })?;
                Ok(Value::String(s.to_string()))
            }
        },
    }
}

/// Untuk ujian / CLI: id rekod contoh.
#[allow(dead_code)]
pub fn dummy_id() -> Uuid {
    Uuid::nil()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_and_ddl_demo() {
        let raw = json!({
            "kod": "demo_rekod",
            "nama": "Demo Rekod",
            "keterangan": "Fixture sintetik",
            "roles": ["PEGAWAI", "SUPER_ADMIN"],
            "sort_order": 910,
            "menu_group": "operasi",
            "fields": [
                {"name": "tajuk", "type": "text", "required": true, "searchable": true},
                {"name": "jumlah", "type": "decimal", "required": false},
                {"name": "aktif", "type": "boolean", "required": true},
                {"name": "tarikh", "type": "date"},
                {"name": "status", "type": "select", "required": true, "options": ["BARU", "SELESAI"]}
            ]
        });
        let spec: ModuleJsonSpec = serde_json::from_value(raw).unwrap();
        let spec = validate_spec(spec).unwrap();
        let sql = generate_migration_sql(&spec).unwrap();
        assert!(sql.contains("CREATE TABLE IF NOT EXISTS mod_demo_rekod"));
        assert!(sql.contains("tajuk TEXT NOT NULL"));
        assert!(sql.contains("jumlah NUMERIC(18,4)"));
        assert!(sql.contains("INSERT INTO module_registry"));
        assert!(sql.contains("/registry/demo_rekod"));
    }

    #[test]
    fn reject_bad_kod() {
        let spec = ModuleJsonSpec {
            kod: "Bad-Kod".into(),
            nama: "X".into(),
            keterangan: String::new(),
            roles: vec!["PEGAWAI".into()],
            sort_order: 1,
            menu_title: None,
            menu_icon: None,
            menu_group: None,
            fields: vec![FieldSpec {
                name: "a".into(),
                field_type: FieldType::Text,
                label: None,
                required: false,
                searchable: false,
                sensitive: false,
                options: None,
                lookup: None,
                lookup_parent: None,
            }],
            workflow: None,
            governance: None,
        };
        assert!(validate_spec(spec).is_err());
    }
}
