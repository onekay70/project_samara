//! API inbox notifikasi (milik pengguna yang log masuk sahaja).

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    error::AppError,
    middleware::AuthUser,
    models::{NotificationListQuery, UserNotification},
    state::AppState,
};

/// GET /api/notifications
pub async fn list_mine(
    State(state): State<AppState>,
    u: AuthUser,
    Query(q): Query<NotificationListQuery>,
) -> Result<Json<Value>, AppError> {
    let page = q.page.max(1);
    let pp = q.per_page.clamp(1, 50);
    let offset = (page - 1) * pp;

    let (total,): (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*)
           FROM notification_recipients nr
           JOIN notifications n ON n.id = nr.notification_id
           WHERE nr.user_id = $1
             AND ($2::bool = FALSE OR nr.read_at IS NULL)"#,
    )
    .bind(u.id)
    .bind(q.unread_only)
    .fetch_one(&state.db)
    .await?;

    let rows: Vec<UserNotification> = sqlx::query_as(
        r#"SELECT n.id, n.kind, n.title, n.body, n.created_at, nr.read_at
           FROM notification_recipients nr
           JOIN notifications n ON n.id = nr.notification_id
           WHERE nr.user_id = $1
             AND ($2::bool = FALSE OR nr.read_at IS NULL)
           ORDER BY n.created_at DESC
           LIMIT $3 OFFSET $4"#,
    )
    .bind(u.id)
    .bind(q.unread_only)
    .bind(pp)
    .bind(offset)
    .fetch_all(&state.db)
    .await?;

    let pages = ((total as f64) / (pp as f64)).ceil() as i64;
    Ok(Json(json!({
        "data": rows,
        "page": page,
        "per_page": pp,
        "total": total,
        "total_pages": pages.max(1),
    })))
}

/// GET /api/notifications/unread-count
pub async fn unread_count(
    State(state): State<AppState>,
    u: AuthUser,
) -> Result<Json<Value>, AppError> {
    let (count,): (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*)
           FROM notification_recipients
           WHERE user_id = $1 AND read_at IS NULL"#,
    )
    .bind(u.id)
    .fetch_one(&state.db)
    .await?;
    Ok(Json(json!({ "count": count })))
}

/// POST /api/notifications/:id/read
pub async fn mark_read(
    State(state): State<AppState>,
    u: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, AppError> {
    let n = sqlx::query(
        r#"UPDATE notification_recipients
           SET read_at = COALESCE(read_at, NOW())
           WHERE notification_id = $1 AND user_id = $2"#,
    )
    .bind(id)
    .bind(u.id)
    .execute(&state.db)
    .await?
    .rows_affected();

    if n == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Json(json!({ "status": "ok", "id": id })))
}

/// POST /api/notifications/read-all
pub async fn mark_all_read(
    State(state): State<AppState>,
    u: AuthUser,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let n = sqlx::query(
        r#"UPDATE notification_recipients
           SET read_at = NOW()
           WHERE user_id = $1 AND read_at IS NULL"#,
    )
    .bind(u.id)
    .execute(&state.db)
    .await?
    .rows_affected();

    Ok((
        StatusCode::OK,
        Json(json!({ "status": "ok", "updated": n })),
    ))
}
