//! Pertanyaan pengguna yang dikongsi antara modul.

use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    error::AppError,
    models::{UserView, USER_VIEW_COLUMNS},
};

/// Ambil satu pengguna (dengan peranan lengkap) mengikut id.
pub async fn fetch_user_view(db: &PgPool, id: Uuid) -> Result<Option<UserView>, AppError> {
    let sql = format!("SELECT {USER_VIEW_COLUMNS} FROM users u WHERE u.id = $1");
    Ok(sqlx::query_as(&sql).bind(id).fetch_optional(db).await?)
}
