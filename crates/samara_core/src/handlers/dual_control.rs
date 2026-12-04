//! API + halaman dual-control (Super Admin).

use axum::{
    extract::{Path, Query, State},
    response::Html,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    app::html_page,
    error::AppError,
    handlers::{audit, registry_crud},
    middleware::{ClientCtx, SuperAdmin, SuperAdminPage},
    services::{dual_control, log_audit},
    state::AppState,
};

const PAGE: &str = include_str!("../../templates/dual_control.html");

/// GET /admin/dual-control
pub async fn page(State(s): State<AppState>, SuperAdminPage(_): SuperAdminPage) -> Html<String> {
    html_page(PAGE, &s.app_name)
}

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    #[serde(default)]
    pub status: Option<String>,
}

/// GET /api/admin/dual-control — senarai PENDING (atau `?status=all`).
pub async fn list_pending(
    State(s): State<AppState>,
    SuperAdmin(_me): SuperAdmin,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, AppError> {
    let filter = q.status.as_deref().unwrap_or("pending");
    let items = dual_control::list_actions(&s.db, filter, 50).await?;
    Ok(Json(json!({
        "dual_control_enabled": s.dual_control,
        "items": items,
    })))
}

#[derive(Debug, Deserialize)]
pub struct NoteBody {
    #[serde(default)]
    pub note: Option<String>,
}

/// POST /api/admin/dual-control/:id/approve — Super lain lulus & laksana.
pub async fn approve(
    State(s): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
    Json(_body): Json<NoteBody>,
) -> Result<Json<Value>, AppError> {
    let row = dual_control::claim_for_approve(&s.db, id, me.id).await?;

    let exec = match row.action_kod.as_str() {
        dual_control::ACTION_AUDIT_PURGE => {
            audit::execute_purge_from_payload(&s, &me, &ctx, &row.payload).await
        }
        dual_control::ACTION_RETENTION_LUPUS => {
            registry_crud::execute_retention_lupus_from_payload(&s, &me, &ctx, &row.payload).await
        }
        dual_control::ACTION_RETENTION_RUN => {
            let r = crate::services::retention::run_once(&s.db).await?;
            Ok(json!({
                "status": "ok",
                "result": r,
            }))
        }
        other => Err(AppError::BadRequest(format!(
            "action_kod tidak dikenali: {other}"
        ))),
    };

    match exec {
        Ok(result) => {
            dual_control::mark_executed(&s.db, id, me.id, result.clone()).await?;
            log_audit(
                &s.db,
                Some(me.id),
                Some(&me.nama_penuh),
                "DUAL_APPROVE",
                "SYSTEM",
                Some(&id.to_string()),
                Some(&row.action_kod),
                Some(&ctx.ip),
                ctx.ua.as_deref(),
            )
            .await;
            Ok(Json(json!({
                "status": "executed",
                "dual_id": id,
                "action_kod": row.action_kod,
                "result": result,
            })))
        }
        Err(e) => {
            let msg = e.to_string();
            let _ = dual_control::mark_failed(&s.db, id, me.id, &msg).await;
            Err(e)
        }
    }
}

/// POST /api/admin/dual-control/:id/reject
pub async fn reject(
    State(s): State<AppState>,
    SuperAdmin(me): SuperAdmin,
    ctx: ClientCtx,
    Path(id): Path<Uuid>,
    Json(body): Json<NoteBody>,
) -> Result<Json<Value>, AppError> {
    dual_control::reject(&s.db, id, me.id, body.note.as_deref()).await?;
    log_audit(
        &s.db,
        Some(me.id),
        Some(&me.nama_penuh),
        "DUAL_REJECT",
        "SYSTEM",
        Some(&id.to_string()),
        body.note.as_deref(),
        Some(&ctx.ip),
        ctx.ua.as_deref(),
    )
    .await;
    Ok(Json(json!({ "status": "rejected", "dual_id": id })))
}
