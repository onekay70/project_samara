//! Portal pengguna awam — ringkasan dashboard + API ringkas.

use axum::{extract::State, routing::get, Json, Router};
use serde_json::{json, Value};
use sqlx::PgPool;

use samara_core::{error::AppError, middleware::AuthUser, state::AppState};

pub const KOD: &str = "portal";

pub fn router() -> Router<AppState> {
    Router::new().route("/api/portal/ringkasan", get(ringkasan))
}

/// GET /api/portal/ringkasan — kaunter aktiviti sendiri (aduan + tempahan).
async fn ringkasan(
    State(s): State<AppState>,
    u: AuthUser,
) -> Result<Json<Value>, AppError> {
    let aduan = count_aduan(&s.db, u.id).await?;
    let pinjam = count_peminjaman(&s.db, u.id).await?;
    let dokumen = count_dokumen_awam(&s.db).await?;

    Ok(Json(json!({
        "nama": u.nama_penuh,
        "role": u.role,
        "aduan": aduan,
        "peminjaman": pinjam,
        "dokumen_awam": dokumen,
        "pautan": {
            "dashboard": "/portal/dashboard",
            "aduan": "/aduan",
            "peminjaman": "/peminjaman",
            "dokumen": "/dokumen",
        }
    })))
}

async fn count_aduan(db: &PgPool, uid: uuid::Uuid) -> Result<Value, AppError> {
    let row: (i64, i64, i64) = sqlx::query_as(
        r#"SELECT
             COUNT(*)::bigint,
             COUNT(*) FILTER (WHERE status IN ('BARU','SEDANG_DIPROSES'))::bigint,
             COUNT(*) FILTER (WHERE status = 'SELESAI')::bigint
           FROM aduan WHERE created_by = $1"#,
    )
    .bind(uid)
    .fetch_one(db)
    .await
    .unwrap_or((0, 0, 0));
    Ok(json!({ "jumlah": row.0, "aktif": row.1, "selesai": row.2 }))
}

async fn count_peminjaman(db: &PgPool, uid: uuid::Uuid) -> Result<Value, AppError> {
    let row: (i64, i64, i64) = sqlx::query_as(
        r#"SELECT
             COUNT(*)::bigint,
             COUNT(*) FILTER (WHERE status IN ('TEMPAHAN','DILULUSKAN','DIPINJAM'))::bigint,
             COUNT(*) FILTER (WHERE status = 'TEMPAHAN')::bigint
           FROM peminjaman WHERE created_by = $1"#,
    )
    .bind(uid)
    .fetch_one(db)
    .await
    .unwrap_or((0, 0, 0));
    Ok(json!({ "jumlah": row.0, "aktif": row.1, "menunggu": row.2 }))
}

async fn count_dokumen_awam(db: &PgPool) -> Result<i64, AppError> {
    let (n,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM dokumen WHERE skop = 'AWAM' AND status = 'AKTIF'",
    )
    .fetch_one(db)
    .await
    .unwrap_or((0,));
    Ok(n)
}
