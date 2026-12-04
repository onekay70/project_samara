use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
use tower_sessions::Session;

use crate::{error::AppError, middleware::auth::load_live_user, state::AppState};

/// Middleware global untuk sesi:
///  1. Semak sesi terhadap DB (status AKTIF, versi sesi, roles terkini).
///     Sesi yang tidak lagi sah dibatalkan (`flush`) dan permintaan diteruskan
///     sebagai tanpa-login. Jika sah, `LiveUser` diletakkan dalam extensions
///     untuk digunakan oleh extractor `AuthUser`.
///  2. Halang akses jika pengguna belum tukar kata laluan (flag daripada DB).
///     Laluan yang DIBENARKAN: /kemaskini-kata-laluan, /api/auth/change-password,
///     /api/auth/logout, /api/auth/me, /static/*.
pub async fn enforce_pw_change(
    State(state): State<AppState>,
    session: Session,
    mut req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let mut must = false;

    // Hanya sentuh DB jika sesi mempunyai user_id
    let has_user = session
        .get::<uuid::Uuid>(crate::middleware::auth::SESSION_USER_ID)
        .await
        .ok()
        .flatten()
        .is_some();

    if has_user {
        match load_live_user(&state.db, &session).await? {
            Some(u) => {
                must = u.require_password_change;
                req.extensions_mut().insert(u);
            }
            None => {
                // Sesi lapuk / pengguna dipadam / dinyahaktif / dibatalkan
                let _ = session.flush().await;
            }
        }
    }

    if must {
        let path = req.uri().path();
        let allow = path.starts_with("/kemaskini-kata-laluan")
            || path.starts_with("/api/auth/change-password")
            || path.starts_with("/api/auth/logout")
            || path.starts_with("/api/auth/me")
            || path.starts_with("/static/");

        if !allow {
            return Err(AppError::Redirect("/kemaskini-kata-laluan".into()));
        }
    }
    Ok(next.run(req).await)
}
