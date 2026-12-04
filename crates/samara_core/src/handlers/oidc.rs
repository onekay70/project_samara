//! OIDC start + callback (Fasa O).

use axum::{
    extract::{Query, State},
    response::{IntoResponse, Redirect, Response},
};
use openidconnect::{
    core::CoreAuthenticationFlow, AuthorizationCode, CsrfToken, Nonce, PkceCodeChallenge,
    PkceCodeVerifier, Scope, TokenResponse,
};
use serde::Deserialize;
use tower_sessions::Session;
use uuid::Uuid;

use crate::{
    error::AppError,
    handlers::auth::{establish_login_session, hash_password_async, redirect_for_user, sess_err},
    middleware::ClientCtx,
    models::{perms, roles},
    services::{generate_password, log_audit, oidc::OidcRuntime},
    state::AppState,
};

const S_STATE: &str = "oidc_state";
const S_NONCE: &str = "oidc_nonce";
const S_PKCE: &str = "oidc_pkce";
/// JWT ID token — untuk `id_token_hint` semasa RP logout.
pub const S_ID_TOKEN: &str = "oidc_id_token";

fn login_err(msg: &str) -> Redirect {
    let q = urlencoding_simple(msg);
    Redirect::to(&format!("/login?ralat={q}"))
}

fn urlencoding_simple(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' | '~' => c.to_string(),
            ' ' => "+".into(),
            _ => format!("%{:02X}", c as u8),
        })
        .collect()
}

fn require_oidc(s: &AppState) -> Result<&OidcRuntime, AppError> {
    s.oidc.as_deref().ok_or(AppError::NotFound)
}

/// GET /auth/oidc/start
pub async fn start(
    State(s): State<AppState>,
    session: Session,
) -> Result<Response, AppError> {
    let oidc = require_oidc(&s)?;
    let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
    let mut auth = oidc.client.authorize_url(
        CoreAuthenticationFlow::AuthorizationCode,
        CsrfToken::new_random,
        Nonce::new_random,
    );
    for sc in &oidc.settings.scopes {
        if sc != "openid" {
            auth = auth.add_scope(Scope::new(sc.clone()));
        }
    }
    let (url, csrf, nonce) = auth.set_pkce_challenge(challenge).url();

    session
        .insert(S_STATE, csrf.secret().clone())
        .await
        .map_err(sess_err)?;
    session
        .insert(S_NONCE, nonce.secret().clone())
        .await
        .map_err(sess_err)?;
    session
        .insert(S_PKCE, verifier.secret().clone())
        .await
        .map_err(sess_err)?;

    Ok(Redirect::to(url.as_str()).into_response())
}

#[derive(Debug, Deserialize)]
pub struct CallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
    pub error_description: Option<String>,
}

/// GET /auth/oidc/callback
pub async fn callback(
    State(s): State<AppState>,
    session: Session,
    ctx: ClientCtx,
    Query(q): Query<CallbackQuery>,
) -> Result<Response, AppError> {
    let oidc = match require_oidc(&s) {
        Ok(o) => o,
        Err(_) => return Ok(login_err("SSO tidak diaktifkan.").into_response()),
    };

    if let Some(err) = q.error.as_deref() {
        let detail = q.error_description.as_deref().unwrap_or(err);
        return Ok(login_err(&format!("SSO ditolak: {detail}")).into_response());
    }

    let code = q.code.as_deref().unwrap_or("").trim();
    let state = q.state.as_deref().unwrap_or("").trim();
    if code.is_empty() || state.is_empty() {
        return Ok(login_err("Respons SSO tidak lengkap.").into_response());
    }

    let expect_state: String = session
        .remove(S_STATE)
        .await
        .map_err(sess_err)?
        .ok_or_else(|| AppError::BadRequest("Sesi SSO hilang (state).".into()))?;
    if expect_state != state {
        return Ok(login_err("State SSO tidak sepadan.").into_response());
    }
    let nonce_s: String = session
        .remove(S_NONCE)
        .await
        .map_err(sess_err)?
        .ok_or_else(|| AppError::BadRequest("Sesi SSO hilang (nonce).".into()))?;
    let pkce_s: String = session
        .remove(S_PKCE)
        .await
        .map_err(sess_err)?
        .ok_or_else(|| AppError::BadRequest("Sesi SSO hilang (PKCE).".into()))?;

    let token = oidc
        .client
        .exchange_code(AuthorizationCode::new(code.to_string()))
        .map_err(|e| AppError::BadRequest(format!("Tukar kod SSO gagal: {e}")))?
        .set_pkce_verifier(PkceCodeVerifier::new(pkce_s))
        .request_async(&oidc.http)
        .await
        .map_err(|e| AppError::BadRequest(format!("Tukar kod SSO gagal: {e}")))?;

    let id_token = token
        .id_token()
        .ok_or_else(|| AppError::BadRequest("IdP tidak menghantar ID token.".into()))?;
    let id_token_raw = id_token.to_string();
    let nonce = Nonce::new(nonce_s);
    let claims = id_token
        .claims(&oidc.client.id_token_verifier(), &nonce)
        .map_err(|e| AppError::BadRequest(format!("ID token tidak sah: {e}")))?;

    let sub = claims.subject().to_string();
    let emel = claims
        .email()
        .map(|e| e.as_str().trim().to_ascii_lowercase())
        .filter(|e| !e.is_empty())
        .ok_or_else(|| AppError::BadRequest("IdP tidak memberi emel.".into()))?;
    if let Some(verified) = claims.email_verified() {
        if !verified {
            return Ok(login_err("Emel IdP belum disahkan.").into_response());
        }
    }
    let nama = claims
        .name()
        .and_then(|n| n.get(None))
        .map(|n| n.to_string())
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| emel.clone());

    let user_id = upsert_oidc_user(&s, &sub, &emel, &nama).await?;

    let (status, locked_until, session_version, require_password_change): (
        String,
        Option<chrono::DateTime<chrono::Utc>>,
        i32,
        bool,
    ) = sqlx::query_as(
        "SELECT status, locked_until, session_version, require_password_change FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_one(&s.db)
    .await?;

    if status != "AKTIF" {
        return Ok(login_err("Akaun tidak aktif.").into_response());
    }
    if locked_until.is_some_and(|t| t > chrono::Utc::now()) {
        return Ok(login_err("Akaun dikunci sementara.").into_response());
    }

    let user_roles = crate::services::get_user_roles(&s.db, user_id).await?;
    let is_super = crate::services::roles_grant(&s.db, &user_roles, perms::SEMUA).await?;
    let is_admin = crate::services::roles_grant(&s.db, &user_roles, perms::ADMIN_AKSES).await?;
    let is_pegawai = user_roles.iter().any(|r| r == roles::PEGAWAI);

    establish_login_session(&session, user_id, session_version).await?;
    session
        .insert(S_ID_TOKEN, id_token_raw)
        .await
        .map_err(sess_err)?;

    s.metrics.inc_oidc_login();
    s.metrics.inc_login_ok();

    log_audit(
        &s.db,
        Some(user_id),
        Some(&emel),
        "LOGIN",
        "AUTH",
        None,
        Some("via=OIDC"),
        Some(&ctx.ip),
        ctx.ua.as_deref(),
    )
    .await;

    let totp_enabled: bool =
        sqlx::query_scalar("SELECT COALESCE(totp_enabled, FALSE) FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_one(&s.db)
            .await?;
    let must_setup_mfa =
        !totp_enabled && crate::app::role_list_hit(&user_roles, s.mfa_enforce_roles.as_ref());

    // Pengguna SSO tidak dipaksa tukar kata laluan (hash rawak) kecuali akaun sedia ada
    let dest = if require_password_change && !is_super {
        "/kemaskini-kata-laluan"
    } else if must_setup_mfa {
        "/admin/mfa"
    } else {
        redirect_for_user(is_super, is_pegawai, is_admin)
    };

    Ok(Redirect::to(dest).into_response())
}

async fn upsert_oidc_user(
    s: &AppState,
    sub: &str,
    emel: &str,
    nama: &str,
) -> Result<Uuid, AppError> {
    if let Some(id) = sqlx::query_scalar::<_, Uuid>("SELECT id FROM users WHERE oidc_sub = $1")
        .bind(sub)
        .fetch_optional(&s.db)
        .await?
    {
        return Ok(id);
    }

    if let Some((id,)) = sqlx::query_as::<_, (Uuid,)>(
        "SELECT id FROM users WHERE lower(emel) = $1",
    )
    .bind(emel)
    .fetch_optional(&s.db)
    .await?
    {
        sqlx::query("UPDATE users SET oidc_sub = $1 WHERE id = $2 AND oidc_sub IS NULL")
            .bind(sub)
            .bind(id)
            .execute(&s.db)
            .await?;
        return Ok(id);
    }

    let default_role: Option<String> =
        sqlx::query_scalar("SELECT kod::text FROM roles WHERE is_default")
            .fetch_optional(&s.db)
            .await?;
    let role = default_role.unwrap_or_else(|| roles::PENGGUNA_LUARAN.to_string());

    let raw = generate_password();
    let hash = hash_password_async(raw).await?;

    let mut tx = s.db.begin().await?;
    let (id,): (Uuid,) = sqlx::query_as(
        r#"INSERT INTO users
            (nama_penuh, emel, kata_laluan_hash, status, require_password_change, oidc_sub)
           VALUES ($1, $2, $3, 'AKTIF', FALSE, $4)
           RETURNING id"#,
    )
    .bind(nama.trim())
    .bind(emel)
    .bind(&hash)
    .bind(sub)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO user_roles (user_id, role_kod) VALUES ($1, $2)")
        .bind(id)
        .bind(&role)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(id)
}
