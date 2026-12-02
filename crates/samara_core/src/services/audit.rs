use sqlx::PgPool;
use uuid::Uuid;

/// Rekod aktiviti ke `audit_trails`. Semua parameter optional kecuali action/module.
/// Kegagalan log TIDAK menghalang operasi utama — hanya direkod ke tracing.
#[expect(clippy::too_many_arguments, reason = "audit event fields match the audit table columns")]
pub async fn log_audit(
    db:         &PgPool,
    user_id:    Option<Uuid>,
    user_emel:  Option<&str>,
    action:     &str,
    module:     &str,
    entity:     Option<&str>,
    detail:     Option<&str>,
    ip:         Option<&str>,
    user_agent: Option<&str>,
) {
    let res = sqlx::query(
        r#"INSERT INTO audit_trails
            (user_id, user_emel, action, module, entity, detail, ip_address, user_agent)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8)"#,
    )
    .bind(user_id)
    .bind(user_emel)
    .bind(action)
    .bind(module)
    .bind(entity)
    .bind(detail)
    .bind(ip)
    .bind(user_agent)
    .execute(db)
    .await;

    if let Err(e) = res {
        tracing::error!("Audit log gagal [{module}/{action}]: {e}");
    }
}