//! Persist inbox notifikasi + fan-out penerima + isyarat SSE.

use chrono::Utc;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    error::AppError,
    models::{notif_kinds, NotificationEvent},
    state::AppState,
};

/// Pengguna aktif dengan `admin.akses` atau `*`.
pub async fn admin_recipient_ids(db: &PgPool) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        r#"SELECT DISTINCT u.id
           FROM users u
           JOIN user_roles ur ON ur.user_id = u.id
           JOIN roles r ON r.kod = ur.role_kod
           WHERE u.status = 'AKTIF'
             AND ('*' = ANY(r.kebenaran) OR 'admin.akses' = ANY(r.kebenaran))"#,
    )
    .fetch_all(db)
    .await
}

/// Pegawai dalaman + super admin (untuk makluman domain).
pub async fn staff_recipient_ids(db: &PgPool) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        r#"SELECT DISTINCT u.id
           FROM users u
           JOIN user_roles ur ON ur.user_id = u.id
           JOIN roles r ON r.kod = ur.role_kod
           WHERE u.status = 'AKTIF'
             AND (
               r.kod IN ('SUPER_ADMIN', 'PEGAWAI')
               OR '*' = ANY(r.kebenaran)
             )"#,
    )
    .fetch_all(db)
    .await
}

async fn insert_with_recipients(
    db: &PgPool,
    kind: &str,
    title: &str,
    body: &str,
    recipients: &[Uuid],
) -> Result<Uuid, sqlx::Error> {
    let mut tx = db.begin().await?;
    let id: Uuid = sqlx::query_scalar(
        r#"INSERT INTO notifications (kind, title, body)
           VALUES ($1, $2, $3) RETURNING id"#,
    )
    .bind(kind)
    .bind(title)
    .bind(body)
    .fetch_one(&mut *tx)
    .await?;

    for uid in recipients {
        sqlx::query(
            r#"INSERT INTO notification_recipients (notification_id, user_id)
               VALUES ($1, $2)
               ON CONFLICT DO NOTHING"#,
        )
        .bind(id)
        .bind(uid)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(id)
}

fn wake(state: &AppState) {
    let _ = state
        .notif_tx
        .send(NotificationEvent::InboxChanged { at: Utc::now() });
}

/// Pendaftaran awam → inbox admin.
pub async fn emit_new_external_user(
    state: &AppState,
    nama: &str,
    emel: &str,
) -> Result<Option<Uuid>, AppError> {
    let recipients = admin_recipient_ids(&state.db).await?;
    if recipients.is_empty() {
        let _ = state.notif_tx.send(NotificationEvent::NewExternalUser {
            nama: nama.to_owned(),
            emel: emel.to_owned(),
            at: Utc::now(),
        });
        return Ok(None);
    }
    let title = "Pendaftaran Pengguna Baharu";
    let body = format!("{nama} · {emel}");
    let id = insert_with_recipients(
        &state.db,
        notif_kinds::NEW_EXTERNAL_USER,
        title,
        &body,
        &recipients,
    )
    .await?;
    let _ = state.notif_tx.send(NotificationEvent::NewExternalUser {
        nama: nama.to_owned(),
        emel: emel.to_owned(),
        at: Utc::now(),
    });
    wake(state);
    Ok(Some(id))
}

/// Persist makluman domain kepada staf (tanpa SSE). Untuk watcher latar.
pub async fn persist_domain_alert(
    db: &PgPool,
    title: &str,
    body: &str,
) -> Result<Option<Uuid>, AppError> {
    let recipients = staff_recipient_ids(db).await?;
    if recipients.is_empty() {
        return Ok(None);
    }
    let id =
        insert_with_recipients(db, notif_kinds::DOMAIN_ALERT, title, body, &recipients).await?;
    Ok(Some(id))
}

/// Makluman domain → inbox staf (PEGAWAI + SUPER_ADMIN) + SSE.
pub async fn emit_domain_alert(
    state: &AppState,
    title: String,
    body: String,
) -> Result<Option<Uuid>, AppError> {
    let id = persist_domain_alert(&state.db, &title, &body).await?;
    let _ = state.notif_tx.send(NotificationEvent::DomainAlert {
        title,
        body,
        at: Utc::now(),
    });
    wake(state);
    Ok(id)
}

/// Hantar notifikasi kepada senarai penerima tertentu (ujian / lanjutan).
pub async fn emit_to_users(
    state: &AppState,
    kind: &str,
    title: &str,
    body: &str,
    recipients: &[Uuid],
) -> Result<Option<Uuid>, AppError> {
    if recipients.is_empty() {
        return Ok(None);
    }
    let id = insert_with_recipients(&state.db, kind, title, body, recipients).await?;
    wake(state);
    Ok(Some(id))
}
