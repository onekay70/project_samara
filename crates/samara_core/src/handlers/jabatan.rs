//! Senarai master jabatan/unit (Fasa Q).

use axum::{extract::State, Json};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    error::AppError,
    middleware::{AuthUser, SuperAdmin},
    state::AppState,
};

/// GET /api/jabatan — dropdown (pengguna log masuk).
pub async fn list_public(State(s): State<AppState>, _u: AuthUser) -> Result<Json<Value>, AppError> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        r#"SELECT kod, nama FROM org_jabatan
           WHERE aktif = TRUE
           ORDER BY sort_order, nama"#,
    )
    .fetch_all(&s.db)
    .await?;
    Ok(Json(json!({
        "items": rows.into_iter().map(|(kod, nama)| json!({
            "kod": kod,
            "nama": nama,
        })).collect::<Vec<_>>(),
    })))
}

#[derive(Debug, Deserialize)]
pub struct CreateBody {
    pub kod: String,
    pub nama: String,
    #[serde(default)]
    pub sort_order: Option<i32>,
}

/// GET /api/admin/jabatan — Super (termasuk tidak aktif).
pub async fn list_admin(
    State(s): State<AppState>,
    SuperAdmin(_): SuperAdmin,
) -> Result<Json<Value>, AppError> {
    let rows: Vec<(String, String, bool, i32)> = sqlx::query_as(
        r#"SELECT kod, nama, aktif, sort_order FROM org_jabatan
           ORDER BY sort_order, nama"#,
    )
    .fetch_all(&s.db)
    .await?;
    Ok(Json(json!({
        "items": rows.into_iter().map(|(kod, nama, aktif, sort_order)| json!({
            "kod": kod, "nama": nama, "aktif": aktif, "sort_order": sort_order
        })).collect::<Vec<_>>(),
    })))
}

/// POST /api/admin/jabatan
pub async fn create(
    State(s): State<AppState>,
    SuperAdmin(_): SuperAdmin,
    Json(body): Json<CreateBody>,
) -> Result<Json<Value>, AppError> {
    let kod = body.kod.trim().to_ascii_uppercase().replace(' ', "_");
    let nama = body.nama.trim();
    if kod.is_empty() || nama.is_empty() {
        return Err(AppError::BadRequest("kod dan nama wajib".into()));
    }
    if kod.len() > 40 || nama.len() > 120 {
        return Err(AppError::BadRequest("kod/nama terlalu panjang".into()));
    }
    sqlx::query(
        r#"INSERT INTO org_jabatan (kod, nama, sort_order)
           VALUES ($1, $2, $3)
           ON CONFLICT (kod) DO UPDATE SET nama = EXCLUDED.nama, aktif = TRUE"#,
    )
    .bind(&kod)
    .bind(nama)
    .bind(body.sort_order.unwrap_or(100))
    .execute(&s.db)
    .await?;
    Ok(Json(json!({ "kod": kod, "nama": nama })))
}

/// Semak nama jabatan wujud dalam master (atau kosong dibenarkan).
pub async fn validate_jabatan_nama(db: &sqlx::PgPool, nama: Option<&str>) -> Result<(), AppError> {
    let Some(n) = nama.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(());
    };
    let ok: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM org_jabatan WHERE aktif AND nama = $1)")
            .bind(n)
            .fetch_one(db)
            .await?;
    if !ok {
        return Err(AppError::BadRequest(format!(
            "Jabatan `{n}` tidak dalam senarai master — pilih dari /api/jabatan."
        )));
    }
    Ok(())
}
