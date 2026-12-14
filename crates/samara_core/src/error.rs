use axum::{
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Ralat pangkalan data")]
    Database(sqlx::Error),
    #[error("Tidak dibenarkan")]
    Unauthorized,
    #[error("Akses dinafikan")]
    Forbidden,
    #[error("Terlalu banyak permintaan")]
    TooManyRequests,
    #[error("{0}")]
    BadRequest(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    Internal(String),
    #[error("Redirect:{0}")]
    Redirect(String),
    #[error("Tidak dijumpai")]
    NotFound,
}

/// Petakan ralat Postgres yang lazim kepada respons klien yang bermakna
/// (bukan 500):
///   23505 unique_violation      → 409 Conflict
///   23503 foreign_key_violation → 400 Bad Request
///   23514 check_violation       → 400 Bad Request
///   22001 string_data_right_truncation → 400 Bad Request
impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        if let sqlx::Error::Database(db) = &e {
            match db.code().as_deref() {
                Some("23505") => {
                    return AppError::Conflict("Rekod dengan nilai yang sama telah wujud.".into())
                }
                Some("23503") => {
                    return AppError::BadRequest(
                        "Rujukan tidak sah, atau rekod masih digunakan oleh data lain.".into(),
                    )
                }
                Some("23514") => {
                    return AppError::BadRequest(
                        "Nilai tidak memenuhi syarat yang dibenarkan.".into(),
                    )
                }
                Some("22001") => return AppError::BadRequest("Nilai terlalu panjang.".into()),
                _ => {}
            }
        }
        AppError::Database(e)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            AppError::Redirect(to) => {
                (StatusCode::SEE_OTHER, [(header::LOCATION, to)]).into_response()
            }

            AppError::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "ralat": "Sesi tamat atau tidak sah." })),
            )
                .into_response(),

            AppError::Forbidden => (
                StatusCode::FORBIDDEN,
                Json(json!({ "ralat": "Anda tiada kebenaran untuk akses ini." })),
            )
                .into_response(),

            AppError::TooManyRequests => (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({ "ralat": "Terlalu banyak cubaan. Sila cuba sebentar lagi." })),
            )
                .into_response(),

            AppError::BadRequest(m) => {
                (StatusCode::BAD_REQUEST, Json(json!({ "ralat": m }))).into_response()
            }

            AppError::Conflict(m) => {
                (StatusCode::CONFLICT, Json(json!({ "ralat": m }))).into_response()
            }

            AppError::NotFound => (
                StatusCode::NOT_FOUND,
                Json(json!({ "ralat": "Sumber tidak dijumpai." })),
            )
                .into_response(),

            AppError::Database(e) => {
                tracing::error!("DB: {e}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({ "ralat": "Ralat pangkalan data." })),
                )
                    .into_response()
            }

            AppError::Internal(m) => {
                tracing::error!("Internal: {m}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({ "ralat": "Ralat dalaman pelayan." })),
                )
                    .into_response()
            }
        }
    }
}
