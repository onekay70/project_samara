//! Dual-control untuk tindakan merosakkan (Fasa maturity P2).
//! Super A memohon; Super B (akaun berbeza) meluluskan → laksana.

use chrono::{Duration, Utc};
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::AppError;

pub const ACTION_AUDIT_PURGE: &str = "audit.purge";
pub const ACTION_RETENTION_LUPUS: &str = "registry.retention_lupus";
pub const ACTION_RETENTION_RUN: &str = "system.retention_run";

const TTL_HOURS: i64 = 24;

/// `DUAL_CONTROL` env; jika tiada → ikut `SESSION_SECURE`.
pub fn dual_control_from_env(secure: bool) -> bool {
    match crate::services::secrets::env_or_file("DUAL_CONTROL") {
        Some(v) => matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        ),
        None => secure,
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct DualAction {
    pub id: Uuid,
    pub action_kod: String,
    pub payload: Value,
    pub requested_by: Uuid,
    pub status: String,
}

#[derive(Debug, sqlx::FromRow)]
struct DualActionListRow {
    id: Uuid,
    action_kod: String,
    payload: Value,
    requested_by: Uuid,
    requested_by_emel: Option<String>,
    status: String,
    requested_at: chrono::DateTime<Utc>,
    expires_at: chrono::DateTime<Utc>,
    approved_by: Option<Uuid>,
    approved_by_emel: Option<String>,
}

pub async fn enqueue(
    db: &PgPool,
    action_kod: &str,
    payload: Value,
    requested_by: Uuid,
) -> Result<Uuid, AppError> {
    let expires = Utc::now() + Duration::hours(TTL_HOURS);
    let (id,): (Uuid,) = sqlx::query_as(
        r#"INSERT INTO dual_control_actions
             (action_kod, payload, requested_by, expires_at, status)
           VALUES ($1, $2, $3, $4, 'PENDING')
           RETURNING id"#,
    )
    .bind(action_kod)
    .bind(payload)
    .bind(requested_by)
    .bind(expires)
    .fetch_one(db)
    .await?;
    Ok(id)
}

pub async fn get(db: &PgPool, id: Uuid) -> Result<DualAction, AppError> {
    sqlx::query_as(
        r#"SELECT id, action_kod, payload, requested_by, status
           FROM dual_control_actions WHERE id = $1"#,
    )
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or(AppError::NotFound)
}

async fn expire_stale(db: &PgPool) -> Result<(), AppError> {
    let _ = sqlx::query(
        "UPDATE dual_control_actions SET status = 'EXPIRED'
         WHERE status = 'PENDING' AND expires_at < NOW()",
    )
    .execute(db)
    .await?;
    Ok(())
}

/// `pending` = hanya PENDING; `all` = sejarah terkini.
pub async fn list_actions(
    db: &PgPool,
    status_filter: &str,
    limit: i64,
) -> Result<Vec<Value>, AppError> {
    expire_stale(db).await?;
    let limit = limit.clamp(1, 100);
    let pending_only = !matches!(
        status_filter.trim().to_ascii_lowercase().as_str(),
        "all" | "history"
    );

    let rows: Vec<DualActionListRow> = if pending_only {
        sqlx::query_as(
            r#"SELECT d.id, d.action_kod, d.payload, d.requested_by, u.emel AS requested_by_emel,
                      d.status, d.requested_at, d.expires_at, d.approved_by, a.emel AS approved_by_emel
               FROM dual_control_actions d
               LEFT JOIN users u ON u.id = d.requested_by
               LEFT JOIN users a ON a.id = d.approved_by
               WHERE d.status = 'PENDING'
               ORDER BY d.requested_at DESC
               LIMIT $1"#,
        )
        .bind(limit)
        .fetch_all(db)
        .await?
    } else {
        sqlx::query_as(
            r#"SELECT d.id, d.action_kod, d.payload, d.requested_by, u.emel AS requested_by_emel,
                      d.status, d.requested_at, d.expires_at, d.approved_by, a.emel AS approved_by_emel
               FROM dual_control_actions d
               LEFT JOIN users u ON u.id = d.requested_by
               LEFT JOIN users a ON a.id = d.approved_by
               ORDER BY d.requested_at DESC
               LIMIT $1"#,
        )
        .bind(limit)
        .fetch_all(db)
        .await?
    };

    Ok(rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.id,
                "action_kod": r.action_kod,
                "payload": r.payload,
                "requested_by": r.requested_by,
                "requested_by_emel": r.requested_by_emel,
                "status": r.status,
                "requested_at": r.requested_at,
                "expires_at": r.expires_at,
                "approved_by": r.approved_by,
                "approved_by_emel": r.approved_by_emel,
            })
        })
        .collect())
}

pub async fn list_pending(db: &PgPool, limit: i64) -> Result<Vec<Value>, AppError> {
    list_actions(db, "pending", limit).await
}

pub async fn mark_executed(
    db: &PgPool,
    id: Uuid,
    approved_by: Uuid,
    result: Value,
) -> Result<(), AppError> {
    let n = sqlx::query(
        r#"UPDATE dual_control_actions
           SET status = 'EXECUTED', approved_by = $2, approved_at = NOW(), result = $3
           WHERE id = $1 AND status = 'PENDING' AND expires_at >= NOW()"#,
    )
    .bind(id)
    .bind(approved_by)
    .bind(result)
    .execute(db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(AppError::Conflict(
            "Permintaan dual-control tidak lagi PENDING / telah tamat.".into(),
        ));
    }
    Ok(())
}

pub async fn mark_failed(
    db: &PgPool,
    id: Uuid,
    approved_by: Uuid,
    err: &str,
) -> Result<(), AppError> {
    let _ = sqlx::query(
        r#"UPDATE dual_control_actions
           SET status = 'FAILED', approved_by = $2, approved_at = NOW(),
               result = jsonb_build_object('ralat', $3::text)
           WHERE id = $1 AND status = 'PENDING'"#,
    )
    .bind(id)
    .bind(approved_by)
    .bind(err)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn reject(
    db: &PgPool,
    id: Uuid,
    rejected_by: Uuid,
    note: Option<&str>,
) -> Result<(), AppError> {
    let row = get(db, id).await?;
    if row.status != "PENDING" {
        return Err(AppError::Conflict("Status bukan PENDING.".into()));
    }
    if row.requested_by == rejected_by {
        return Err(AppError::BadRequest(
            "Pemohon tidak boleh menolak permintaan sendiri — biar Super lain, atau biarkan tamat."
                .into(),
        ));
    }
    let n = sqlx::query(
        r#"UPDATE dual_control_actions
           SET status = 'REJECTED', approved_by = $2, approved_at = NOW(), note = $3
           WHERE id = $1 AND status = 'PENDING'"#,
    )
    .bind(id)
    .bind(rejected_by)
    .bind(note)
    .execute(db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(AppError::Conflict("Gagal menolak (status berubah).".into()));
    }
    Ok(())
}

/// Pastikan pelulus ≠ pemohon dan masih PENDING.
pub async fn claim_for_approve(
    db: &PgPool,
    id: Uuid,
    approver: Uuid,
) -> Result<DualAction, AppError> {
    let row = get(db, id).await?;
    if row.status != "PENDING" {
        return Err(AppError::Conflict(format!(
            "Status semasa: {} (bukan PENDING).",
            row.status
        )));
    }
    let expired: bool =
        sqlx::query_scalar("SELECT expires_at < NOW() FROM dual_control_actions WHERE id = $1")
            .bind(id)
            .fetch_one(db)
            .await?;
    if expired {
        let _ = sqlx::query(
            "UPDATE dual_control_actions SET status = 'EXPIRED' WHERE id = $1 AND status = 'PENDING'",
        )
        .bind(id)
        .execute(db)
        .await?;
        return Err(AppError::Conflict("Permintaan telah tamat tempoh.".into()));
    }
    if row.requested_by == approver {
        return Err(AppError::BadRequest(
            "Dual-control: pelulus mesti Super Admin berbeza daripada pemohon.".into(),
        ));
    }
    Ok(row)
}

pub fn pending_response(id: Uuid, action_kod: &str) -> Value {
    json!({
        "status": "pending_dual",
        "dual_id": id,
        "action_kod": action_kod,
        "mesej": "Menunggu kelulusan Super Admin lain (dual-control). Sah dalam 24 jam.",
        "approve_url": format!("/api/admin/dual-control/{id}/approve"),
        "ui_url": "/admin/dual-control",
    })
}

/// Notifikasi Super lain (kecuali pemohon).
pub async fn notify_supers(
    state: &crate::state::AppState,
    dual_id: Uuid,
    action_kod: &str,
    requester: Uuid,
) {
    let Ok(mut ids) = crate::services::notifications::admin_recipient_ids(&state.db).await else {
        return;
    };
    ids.retain(|id| *id != requester);
    if ids.is_empty() {
        return;
    }
    let _ = crate::services::notifications::emit_to_users(
        state,
        crate::models::notif_kinds::DUAL_CONTROL,
        "Dual-control menunggu kelulusan",
        &format!("{action_kod} · {dual_id} — buka /admin/dual-control"),
        &ids,
    )
    .await;
}
