use std::{net::SocketAddr, sync::OnceLock};

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tower_sessions::Session;
use uuid::Uuid;

use crate::{
    error::AppError,
    middleware::{
        auth::{SESSION_USER_ID, SESSION_VERSION},
        rate_limit::client_ip,
        AuthUser,
    },
    models::{perms, roles, UserAuthRow, UserLookupRow},
    services::notifications as notif_svc,
    services::{
        address::{self, AddressInput},
        captcha_svc, generate_password, log_audit, password_meets_policy,
        validation::{escape_html, normalize_no_kp, normalize_no_kp_opt},
        MailJob,
    },
    state::AppState,
};

/// Bilangan cubaan log masuk gagal sebelum akaun dikunci.
const MAX_FAILED_ATTEMPTS: i32 = 5;
/// Tempoh kunci akaun (minit).
const LOCK_MINUTES: i32 = 15;

/// Mesej seragam untuk semua kegagalan log masuk (elak pendedahan akaun).
const MSG_LOGIN_GAGAL: &str =
    "Emel atau kata laluan salah. Akaun akan dikunci sementara selepas beberapa cubaan gagal.";

// ---------------------------------------------------------------------
//  Utiliti kata laluan
// ---------------------------------------------------------------------
pub fn hash_password(pw: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(pw.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(format!("hash: {e}")))
}

pub fn verify_password(pw: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .ok()
        .is_some_and(|p| Argon2::default().verify_password(pw.as_bytes(), &p).is_ok())
}

/// Argon2 ialah CPU-intensif — jalankan di thread blocking supaya tidak
/// menyekat worker async.
pub async fn hash_password_async(pw: String) -> Result<String, AppError> {
    tokio::task::spawn_blocking(move || hash_password(&pw))
        .await
        .map_err(|e| AppError::Internal(format!("spawn_blocking: {e}")))?
}

pub async fn verify_password_async(pw: String, hash: String) -> bool {
    tokio::task::spawn_blocking(move || verify_password(&pw, &hash))
        .await
        .unwrap_or(false)
}

/// Hash tipu — digunakan untuk meratakan masa respons apabila emel tidak
/// wujud / akaun dikunci (elak timing side-channel).
pub fn dummy_hash() -> &'static str {
    static DUMMY: OnceLock<String> = OnceLock::new();
    DUMMY.get_or_init(|| hash_password("samara-dummy-password-!1").unwrap_or_default())
}

fn ua_of(headers: &HeaderMap) -> Option<String> {
    headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
}

pub fn sess_err(e: impl std::fmt::Display) -> AppError {
    AppError::Internal(e.to_string())
}

/// Lencongan selepas login / tukar kata laluan.
/// - Super (`*`) → shell admin
/// - Pegawai dalaman → dashboard domain
/// - Peranan admin khas (`admin.akses`) → shell admin
/// - Lain-lain (awam) → portal
pub fn redirect_for_user(is_super: bool, is_pegawai: bool, is_admin: bool) -> &'static str {
    if is_super {
        "/admin/dashboard"
    } else if is_pegawai {
        "/dashboard"
    } else if is_admin {
        "/admin/dashboard"
    } else {
        "/portal/dashboard"
    }
}

/// Cipta sesi log masuk (dikongsi password + OIDC).
pub async fn establish_login_session(
    session: &Session,
    user_id: Uuid,
    session_version: i32,
) -> Result<(), AppError> {
    session.cycle_id().await.map_err(sess_err)?;
    session
        .insert(SESSION_USER_ID, user_id)
        .await
        .map_err(sess_err)?;
    session
        .insert(SESSION_VERSION, session_version)
        .await
        .map_err(sess_err)?;
    Ok(())
}

// ---------------------------------------------------------------------
//  DTO
// ---------------------------------------------------------------------
#[derive(Debug, Deserialize)]
pub struct RegisterPayload {
    pub nama_penuh: String,
    pub emel: String,
    pub no_telefon: Option<String>,
    pub no_kp: String,
    #[serde(flatten)]
    pub alamat: AddressInput,

    /// CAPTCHA wajib (sekali guna) — halang pendaftaran automatik oleh bot.
    #[serde(default)]
    pub captcha_token: Option<String>,
    #[serde(default)]
    pub captcha_answer: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct LoginPayload {
    pub emel: String,
    pub kata_laluan: String,

    /// CAPTCHA wajib untuk SEMUA pengguna.
    #[serde(default)]
    pub captcha_token: Option<String>,
    #[serde(default)]
    pub captcha_answer: Option<u32>,

    /// Kod TOTP 6 digit — wajib jika MFA diaktifkan.
    #[serde(default)]
    pub totp_code: Option<String>,
}

// ---------------------------------------------------------------------
//  POST /api/auth/register   (PENGGUNA_LUARAN)
// ---------------------------------------------------------------------
pub async fn register(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(p): Json<RegisterPayload>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let ip = client_ip(&headers, &addr, state.trust_proxy).to_string();
    let ua = ua_of(&headers);

    // CAPTCHA dahulu (murah; elak kerja DB/Argon2 untuk bot)
    let token = p.captcha_token.as_deref().unwrap_or("");
    let captcha_ok = if token.is_empty() {
        false
    } else {
        captcha_svc::verify_db(
            &state.db,
            &state.captcha_secret,
            token,
            p.captcha_answer.unwrap_or(0),
        )
        .await?
    };
    if !captcha_ok {
        log_audit(
            &state.db,
            None,
            Some(p.emel.trim()),
            "REGISTER_FAILED",
            "AUTH",
            None,
            Some("CAPTCHA salah / kosong / telah digunakan"),
            Some(&ip),
            ua.as_deref(),
        )
        .await;
        return Err(AppError::BadRequest(
            "Jawapan CAPTCHA salah atau tamat tempoh.".into(),
        ));
    }

    let nama = p.nama_penuh.trim();
    let emel = p.emel.trim().to_lowercase();
    let kp = normalize_no_kp(&p.no_kp)?;

    if nama.len() < 3 {
        return Err(AppError::BadRequest("Nama terlalu pendek.".into()));
    }
    if !emel.contains('@') {
        return Err(AppError::BadRequest("Emel tidak sah.".into()));
    }
    let addr_in = address::validate(&state.db, &p.alamat).await?;

    // Semak emel / no_kp telah wujud
    let wujud: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM users WHERE emel = $1 OR no_kp = $2 LIMIT 1")
            .bind(&emel)
            .bind(&kp)
            .fetch_optional(&state.db)
            .await?;
    if wujud.is_some() {
        return Err(AppError::BadRequest(
            "Emel atau No. KP telah didaftarkan.".into(),
        ));
    }

    // === 1. JANA KATA LALUAN RAWAK ===
    let raw_password = generate_password();
    let hash = hash_password_async(raw_password.clone()).await?;

    // Peranan lalai pendaftaran awam (data: roles.is_default). Tiada = pendaftaran ditutup.
    let default_role: Option<String> =
        sqlx::query_scalar("SELECT kod::text FROM roles WHERE is_default")
            .fetch_optional(&state.db)
            .await?;
    let Some(default_role) = default_role else {
        return Err(AppError::BadRequest(
            "Pendaftaran awam tidak dibuka.".into(),
        ));
    };

    let mut tx = state.db.begin().await?;
    address::ensure_poskod(&mut tx, &addr_in).await?;
    let (user_id,): (Uuid,) = sqlx::query_as(
        r#"INSERT INTO users
            (nama_penuh, emel, no_telefon, no_kp, kata_laluan_hash, status, require_password_change,
             alamat, negeri_kod, bandar_kod, poskod_kod)
        VALUES ($1, $2, $3, $4, $5, 'AKTIF', TRUE,
                $6, $7, $8, $9)
        RETURNING id"#,
    )
    .bind(nama)
    .bind(&emel)
    .bind(p.no_telefon.as_deref())
    .bind(&kp)
    .bind(&hash)
    .bind(addr_in.alamat.as_deref())
    .bind(addr_in.negeri_kod.as_deref())
    .bind(addr_in.bandar_kod.as_deref())
    .bind(addr_in.poskod_kod.as_deref())
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query("INSERT INTO user_roles (user_id, role_kod) VALUES ($1, $2)")
        .bind(user_id)
        .bind(&default_role)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    let user = crate::services::fetch_user_view(&state.db, user_id)
        .await?
        .ok_or(AppError::NotFound)?;

    // === 2. HANTAR KATA LALUAN KE EMEL (escape semua nilai) ===
    let nama_h = escape_html(nama);
    let emel_h = escape_html(&emel);
    let pw_h = escape_html(&raw_password);
    let app_h = escape_html(&state.app_name);
    let body = format!(
        r#"
    <div style="font-family:-apple-system,sans-serif;max-width:520px;margin:auto;
                padding:32px;background:#faf9f5;border-radius:12px;color:#1a1a1a">
      <h2 style="margin:0 0 12px">Selamat Datang, {nama_h}!</h2>
      <p style="color:#6b6b6b;line-height:1.6">
        Akaun anda di <b>{app_h}</b> telah berjaya didaftarkan.
        Gunakan kredensial di bawah untuk log masuk kali pertama.
      </p>
      <div style="background:#fff;border:1px solid #e8e6df;border-radius:8px;
                  padding:16px;margin:16px 0;font-family:monospace">
        <div><b>Emel:</b> {emel_h}</div>
        <div><b>Kata Laluan:</b>
          <span style="background:#f6ebe5;padding:2px 8px;border-radius:4px;
                       color:#c96442;font-weight:700">{pw_h}</span>
        </div>
      </div>
      <p style="color:#b3453a;font-size:13px">
        ⚠️ Anda <b>WAJIB</b> menukar kata laluan semasa log masuk pertama.
      </p>
    </div>
    "#
    );

    let _ = state
        .mailer
        .send(MailJob {
            recipient: user.emel.clone(),
            subject: format!("Akaun {app_h} — Kata Laluan Sementara"),
            body_html: body,
            sensitive: true,
        })
        .await;

    // === 3. AUDIT + NOTIF ===
    log_audit(
        &state.db,
        Some(user.id),
        Some(&user.emel),
        "CREATE",
        "USER",
        Some(&format!("users/{}", user.id)),
        Some(&format!(
            "Pendaftaran awam (auto-password): {}",
            user.nama_penuh
        )),
        Some(&ip),
        ua.as_deref(),
    )
    .await;

    let _ = notif_svc::emit_new_external_user(&state, &user.nama_penuh, &user.emel).await;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "status": "ok",
            "mesej":  "Pendaftaran berjaya. Kata laluan sementara telah dihantar ke emel anda.",
            "pengguna": user,
        })),
    ))
}

// ---------------------------------------------------------------------
//  POST /api/auth/login
// ---------------------------------------------------------------------
pub async fn login(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    session: Session,
    Json(p): Json<LoginPayload>,
) -> Result<Json<Value>, AppError> {
    let emel = p.emel.trim().to_lowercase();
    let ip = client_ip(&headers, &addr, state.trust_proxy).to_string();
    let ua = ua_of(&headers);

    // ---- 1. CAPTCHA wajib untuk SEMUA pengguna (sekali guna) ----
    let token = p.captcha_token.as_deref().unwrap_or("");
    let answer = p.captcha_answer.unwrap_or(0);
    let captcha_ok = if token.is_empty() {
        false
    } else {
        captcha_svc::verify_db(&state.db, &state.captcha_secret, token, answer).await?
    };
    if !captcha_ok {
        log_audit(
            &state.db,
            None,
            Some(&emel),
            "LOGIN_FAILED",
            "AUTH",
            None,
            Some("CAPTCHA salah / kosong / telah digunakan"),
            Some(&ip),
            ua.as_deref(),
        )
        .await;
        return Err(AppError::BadRequest(
            "Jawapan CAPTCHA salah atau tamat tempoh.".into(),
        ));
    }

    // ---- 2. Cari pengguna ----
    let row: Option<UserAuthRow> = sqlx::query_as(
        "SELECT id, nama_penuh, kata_laluan_hash, status, require_password_change,
                failed_attempts, locked_until, session_version
         FROM users WHERE emel = $1",
    )
    .bind(&emel)
    .fetch_optional(&state.db)
    .await?;

    let Some(row) = row else {
        // Ratakan masa respons dengan laluan "emel wujud"
        let _ = verify_password_async(p.kata_laluan.clone(), dummy_hash().to_owned()).await;
        log_audit(
            &state.db,
            None,
            Some(&emel),
            "LOGIN_FAILED",
            "AUTH",
            None,
            Some("Emel tidak wujud"),
            Some(&ip),
            ua.as_deref(),
        )
        .await;
        state.metrics.inc_login_fail();
        return Err(AppError::BadRequest(MSG_LOGIN_GAGAL.into()));
    };

    // ---- 3. Lockout ----
    let now = chrono::Utc::now();
    let locked = row.locked_until.is_some_and(|t| t > now);

    if locked {
        let _ = verify_password_async(p.kata_laluan.clone(), dummy_hash().to_owned()).await;
        log_audit(
            &state.db,
            Some(row.id),
            Some(&emel),
            "LOGIN_FAILED",
            "AUTH",
            None,
            Some("Akaun dikunci sementara"),
            Some(&ip),
            ua.as_deref(),
        )
        .await;
        return Err(AppError::BadRequest(MSG_LOGIN_GAGAL.into()));
    }
    // ---- 4. Sahkan kata laluan ----
    let ok = verify_password_async(p.kata_laluan.clone(), row.kata_laluan_hash.clone()).await;
    if !ok {
        let failed_state: Option<(bool,)> = sqlx::query_as(
            r#"UPDATE users SET
                  failed_attempts = CASE
                      WHEN locked_until IS NOT NULL AND locked_until <= NOW() THEN 1
                      ELSE failed_attempts + 1
                  END,
                  locked_until = CASE WHEN
                      CASE
                          WHEN locked_until IS NOT NULL AND locked_until <= NOW() THEN 1
                          ELSE failed_attempts + 1
                      END >= $2
                                      THEN NOW() + make_interval(mins => $3)
                                      ELSE NULL END
               WHERE id = $1 AND (locked_until IS NULL OR locked_until <= NOW())
               RETURNING (locked_until IS NOT NULL)"#,
        )
        .bind(row.id)
        .bind(MAX_FAILED_ATTEMPTS)
        .bind(LOCK_MINUTES)
        .fetch_optional(&state.db)
        .await?;

        let detail = if failed_state.is_none_or(|(locked,)| locked) {
            format!("Kata laluan salah — akaun DIKUNCI {LOCK_MINUTES} minit")
        } else {
            "Kata laluan salah".to_string()
        };
        log_audit(
            &state.db,
            Some(row.id),
            Some(&emel),
            "LOGIN_FAILED",
            "AUTH",
            None,
            Some(&detail),
            Some(&ip),
            ua.as_deref(),
        )
        .await;
        return Err(AppError::BadRequest(MSG_LOGIN_GAGAL.into()));
    }

    if row.status != "AKTIF" {
        log_audit(
            &state.db,
            Some(row.id),
            Some(&emel),
            "LOGIN_FAILED",
            "AUTH",
            None,
            Some("Akaun tidak aktif"),
            Some(&ip),
            ua.as_deref(),
        )
        .await;
        return Err(AppError::BadRequest("Akaun tidak aktif.".into()));
    }

    // Reset secara bersyarat supaya cubaan serentak tidak memintas lockout.
    let unlocked: Option<(Uuid,)> = sqlx::query_as(
        r#"UPDATE users SET failed_attempts = 0, locked_until = NULL
           WHERE id = $1 AND (locked_until IS NULL OR locked_until <= NOW())
           RETURNING id"#,
    )
    .bind(row.id)
    .fetch_optional(&state.db)
    .await?;
    if unlocked.is_none() {
        log_audit(
            &state.db,
            Some(row.id),
            Some(&emel),
            "LOGIN_FAILED",
            "AUTH",
            None,
            Some("Akaun dikunci sementara"),
            Some(&ip),
            ua.as_deref(),
        )
        .await;
        return Err(AppError::BadRequest(MSG_LOGIN_GAGAL.into()));
    }

    // Roles diambil terus dari user_roles
    let roles = crate::services::get_user_roles(&state.db, row.id).await?;
    let primary = roles.first().cloned().unwrap_or_default();
    let is_super = crate::services::roles_grant(&state.db, &roles, perms::SEMUA).await?;
    let is_admin = crate::services::roles_grant(&state.db, &roles, perms::ADMIN_AKSES).await?;
    let is_pegawai = roles.iter().any(|r| r == roles::PEGAWAI);

    // MFA TOTP (jika diaktifkan) — sebelum sesi dicipta
    let (totp_enabled, totp_secret): (bool, Option<String>) =
        sqlx::query_as("SELECT totp_enabled, totp_secret FROM users WHERE id = $1")
            .bind(row.id)
            .fetch_one(&state.db)
            .await?;
    if totp_enabled {
        let code = p.totp_code.as_deref().unwrap_or("").trim();
        let Some(secret_store) = totp_secret.as_deref() else {
            return Err(AppError::Internal("MFA diaktifkan tanpa secret".into()));
        };
        let ok_mfa =
            crate::services::totp::verify_stored(&state.captcha_secret, secret_store, code);
        if !ok_mfa {
            log_audit(
                &state.db,
                Some(row.id),
                Some(&emel),
                "LOGIN_FAILED",
                "AUTH",
                None,
                Some("Kod MFA TOTP salah / kosong"),
                Some(&ip),
                ua.as_deref(),
            )
            .await;
            return Err(AppError::BadRequest(
                "Kod MFA diperlukan atau tidak sah. Sila masukkan kod dari aplikasi authenticator."
                    .into(),
            ));
        }
    }

    // Sesi baharu (cycle id → elak session fixation). Hanya identiti & versi
    // sesi disimpan; roles/status sentiasa dibaca terkini dari DB.
    establish_login_session(&session, row.id, row.session_version).await?;
    state.metrics.inc_login_ok();

    log_audit(
        &state.db,
        Some(row.id),
        Some(&emel),
        "LOGIN",
        "AUTH",
        None,
        None,
        Some(&ip),
        ua.as_deref(),
    )
    .await;

    let must_setup_mfa =
        !totp_enabled && crate::app::role_list_hit(&roles, state.mfa_enforce_roles.as_ref());

    let redirect = if row.require_password_change {
        "/kemaskini-kata-laluan"
    } else if must_setup_mfa {
        "/admin/mfa"
    } else {
        redirect_for_user(is_super, is_pegawai, is_admin)
    };

    Ok(Json(json!({
        "status":   "ok",
        "mesej":    "Log masuk berjaya.",
        "role":     primary,
        "nama":     row.nama_penuh,
        "must_change_password": row.require_password_change,
        "must_setup_mfa": must_setup_mfa,
        "redirect": redirect,
    })))
}

// ---------------------------------------------------------------------
//  POST /api/auth/logout
// ---------------------------------------------------------------------
pub async fn logout(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    session: Session,
) -> Result<Json<Value>, AppError> {
    let oidc_id_token: Option<String> = session
        .get(crate::handlers::oidc::S_ID_TOKEN)
        .await
        .ok()
        .flatten();

    // Cuba ambil identiti sebelum flush
    if let Ok(Some(uid)) = session.get::<Uuid>(SESSION_USER_ID).await {
        log_audit(
            &state.db,
            Some(uid),
            None,
            "LOGOUT",
            "AUTH",
            None,
            Some(if oidc_id_token.is_some() {
                "Log keluar (+OIDC RP)"
            } else {
                "Log keluar"
            }),
            Some(&client_ip(&headers, &addr, state.trust_proxy).to_string()),
            None,
        )
        .await;
    }
    session.flush().await.map_err(sess_err)?;

    // RP-initiated logout jika ada end_session + id_token
    let redirect = state
        .oidc
        .as_ref()
        .zip(oidc_id_token.as_deref())
        .and_then(|(oidc, tok)| oidc.build_logout_url(tok))
        .unwrap_or_else(|| "/".into());

    Ok(Json(json!({ "status": "ok", "redirect": redirect })))
}

// ---------------------------------------------------------------------
//  GET /api/auth/me
// ---------------------------------------------------------------------
pub async fn me(u: AuthUser) -> Json<Value> {
    Json(json!({
        "id":         u.id,
        "nama_penuh": u.nama_penuh,
        "role":       u.role,                                // role utama
        "roles":      u.roles,
        "permissions": u.permissions,
        "jabatan":    u.jabatan,
    }))
}

// ---------------------------------------------------------------------
//  GET /api/auth/captcha  — pulangkan cabaran baharu
// ---------------------------------------------------------------------
#[derive(Serialize)]
pub struct CaptchaResponse {
    pub token: String,
    pub question: String,
}

pub async fn get_captcha(State(state): State<AppState>) -> Json<CaptchaResponse> {
    let (token, question) = captcha_svc::generate(&state.captcha_secret);
    Json(CaptchaResponse { token, question })
}

// ---------------------------------------------------------------------
//  POST /api/auth/change-password  (untuk first-login & reset)
// ---------------------------------------------------------------------
#[derive(Deserialize)]
pub struct ChangePasswordPayload {
    pub kata_laluan_lama: String,
    pub kata_laluan_baharu: String,
}

pub async fn change_password(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    session: Session,
    user: AuthUser,
    Json(p): Json<ChangePasswordPayload>,
) -> Result<Json<Value>, AppError> {
    let uid = user.id;

    password_meets_policy(&p.kata_laluan_baharu)?;
    if p.kata_laluan_baharu == p.kata_laluan_lama {
        return Err(AppError::BadRequest(
            "Kata laluan baharu mesti berbeza daripada kata laluan semasa.".into(),
        ));
    }

    let row: Option<(String,)> = sqlx::query_as("SELECT kata_laluan_hash FROM users WHERE id = $1")
        .bind(uid)
        .fetch_optional(&state.db)
        .await?;

    let hash_lama = row.ok_or(AppError::NotFound)?.0;
    if !verify_password_async(p.kata_laluan_lama.clone(), hash_lama).await {
        log_audit(
            &state.db,
            Some(uid),
            None,
            "LOGIN_FAILED",
            "AUTH",
            Some(&format!("users/{uid}")),
            Some("Tukar kata laluan: kata laluan semasa salah"),
            Some(&client_ip(&headers, &addr, state.trust_proxy).to_string()),
            None,
        )
        .await;
        return Err(AppError::BadRequest("Kata laluan semasa salah.".into()));
    }

    let hash_baru = hash_password_async(p.kata_laluan_baharu.clone()).await?;

    // Naikkan versi sesi → semua sesi LAIN pengguna ini dibatalkan
    let (new_sv,): (i32,) = sqlx::query_as(
        "UPDATE users SET kata_laluan_hash = $1, require_password_change = FALSE,
                          session_version = session_version + 1
         WHERE id = $2 RETURNING session_version",
    )
    .bind(&hash_baru)
    .bind(uid)
    .fetch_one(&state.db)
    .await?;

    // Sesi semasa: ID baharu + versi baharu
    session.cycle_id().await.map_err(sess_err)?;
    session
        .insert(SESSION_USER_ID, uid)
        .await
        .map_err(sess_err)?;
    session
        .insert(SESSION_VERSION, new_sv)
        .await
        .map_err(sess_err)?;

    log_audit(
        &state.db,
        Some(uid),
        Some(&user.nama_penuh),
        "UPDATE",
        "USER",
        Some(&format!("users/{uid}")),
        Some("Kata laluan ditukar"),
        Some(&client_ip(&headers, &addr, state.trust_proxy).to_string()),
        None,
    )
    .await;

    Ok(Json(json!({
        "status":   "ok",
        "mesej":    "Kata laluan berjaya ditukar.",
        "redirect": redirect_for_user(
            user.is_super(),
            user.has_role(roles::PEGAWAI),
            user.is_admin(),
        ),
    })))
}

// ---------------------------------------------------------------------
//  POST /api/auth/forgot-password  (No KP + Emel + CAPTCHA)
// ---------------------------------------------------------------------
#[derive(Deserialize)]
pub struct ForgotPasswordPayload {
    pub no_kp: String,
    pub emel: String,
    pub captcha_token: String,
    pub captcha_answer: u32,
}

pub async fn forgot_password(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(p): Json<ForgotPasswordPayload>,
) -> Result<Json<Value>, AppError> {
    let emel = p.emel.trim().to_lowercase();
    let ip = client_ip(&headers, &addr, state.trust_proxy).to_string();

    if !captcha_svc::verify_db(
        &state.db,
        &state.captcha_secret,
        &p.captcha_token,
        p.captcha_answer,
    )
    .await?
    {
        return Err(AppError::BadRequest(
            "Jawapan CAPTCHA salah atau tamat tempoh.".into(),
        ));
    }

    // Sentiasa pulangkan mesej sama (elak user enumeration)
    let generic_ok = json!({
        "status": "ok",
        "mesej":  "Jika maklumat padan, kata laluan sementara telah dihantar ke emel anda.",
    });

    // Had per-emel (elak emel bombing / mengunci mangsa) — senyap jika melebihi
    if !state
        .forgot_email_limiter
        .check_shared(&state.db, "forgot-email", &emel)
        .await?
    {
        log_audit(
            &state.db,
            None,
            Some(&emel),
            "LOGIN_FAILED",
            "AUTH",
            None,
            Some("Forgot-password: had per-emel dicapai"),
            Some(&ip),
            None,
        )
        .await;
        return Ok(Json(generic_ok));
    }

    let row: Option<(Uuid, String, String, Option<String>, String)> =
        sqlx::query_as("SELECT id, nama_penuh, emel, no_kp, status FROM users WHERE emel = $1")
            .bind(&emel)
            .fetch_optional(&state.db)
            .await?;
    let row = row.map(|(id, nama_penuh, emel, no_kp, status)| {
        (
            UserLookupRow {
                id,
                nama_penuh,
                emel,
                no_kp,
            },
            status,
        )
    });

    let Some((row, status)) = row else {
        log_audit(
            &state.db,
            None,
            Some(&emel),
            "LOGIN_FAILED",
            "AUTH",
            None,
            Some("Forgot-password: emel tiada"),
            Some(&ip),
            None,
        )
        .await;
        return Ok(Json(generic_ok));
    };

    let kp_ok = normalize_no_kp_opt(Some(&p.no_kp))
        .ok()
        .flatten()
        .is_some_and(|k| row.no_kp.as_deref() == Some(k.as_str()));
    if !kp_ok {
        log_audit(
            &state.db,
            Some(row.id),
            Some(&emel),
            "LOGIN_FAILED",
            "AUTH",
            None,
            Some("Forgot-password: No.KP tidak padan"),
            Some(&ip),
            None,
        )
        .await;
        return Ok(Json(generic_ok));
    }
    if status != "AKTIF" {
        log_audit(
            &state.db,
            Some(row.id),
            Some(&emel),
            "LOGIN_FAILED",
            "AUTH",
            None,
            Some("Forgot-password: akaun tidak aktif"),
            Some(&ip),
            None,
        )
        .await;
        return Ok(Json(generic_ok));
    }

    // Jana kata laluan sementara baharu
    let raw = generate_password();
    let hash = hash_password_async(raw.clone()).await?;

    // Reset + buka kunci + batalkan semua sesi sedia ada
    sqlx::query(
        "UPDATE users SET kata_laluan_hash = $1, require_password_change = TRUE,
                          failed_attempts = 0, locked_until = NULL,
                          session_version = session_version + 1
         WHERE id = $2",
    )
    .bind(&hash)
    .bind(row.id)
    .execute(&state.db)
    .await?;

    let nama_h = escape_html(&row.nama_penuh);
    let emel_h = escape_html(&row.emel);
    let pw_h = escape_html(&raw);

    let body = format!(
        r#"
    <div style="font-family:-apple-system,sans-serif;max-width:520px;margin:auto;
                padding:32px;background:#faf9f5;border-radius:12px;color:#1a1a1a">
    <h2 style="margin:0 0 12px">Reset Kata Laluan</h2>
    <p style="color:#6b6b6b;line-height:1.6">
        Salam <b>{nama_h}</b>,<br/>
        Permintaan reset kata laluan untuk akaun <b>{emel_h}</b> telah disahkan.
    </p>
    <div style="background:#fff;border:1px solid #e8e6df;border-radius:8px;
                padding:16px;margin:16px 0;font-family:monospace">
        <div><b>Kata Laluan Sementara:</b>
        <span style="background:#f6ebe5;padding:2px 8px;border-radius:4px;
                    color:#c96442;font-weight:700">{pw_h}</span>
        </div>
    </div>
    <p style="color:#b3453a;font-size:13px">
        ⚠️ Anda <b>WAJIB</b> menukar kata laluan semasa log masuk berikutnya.
    </p>
    </div>
    "#
    );

    let _ = state
        .mailer
        .send(MailJob {
            recipient: row.emel.clone(),
            subject: format!("Reset Kata Laluan {}", escape_html(&state.app_name)),
            body_html: body,
            sensitive: true,
        })
        .await;

    log_audit(
        &state.db,
        Some(row.id),
        Some(&emel),
        "UPDATE",
        "AUTH",
        Some(&format!("users/{}", row.id)),
        Some("Reset kata laluan via forgot-password"),
        Some(&ip),
        None,
    )
    .await;

    Ok(Json(generic_ok))
}

// =====================================================================
//  GET /api/auth/profile  — ambil profil pengguna semasa (untuk prefill)
// =====================================================================
#[derive(Serialize, sqlx::FromRow)]
pub struct ProfileView {
    pub id: Uuid,
    pub nama_penuh: String,
    pub emel: String,
    pub no_telefon: Option<String>,
    pub no_kp: Option<String>,
    pub jabatan: Option<String>,
    pub role: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub alamat: Option<String>,
    pub negeri_kod: Option<String>,
    pub bandar_kod: Option<String>,
    pub poskod_kod: Option<String>,
    /// Poskod 5 digit (untuk medan teks pada borang profil).
    pub poskod: Option<String>,
}

pub async fn get_profile(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<ProfileView>, AppError> {
    let row: Option<ProfileView> = sqlx::query_as(
        r#"SELECT id, nama_penuh, emel, no_telefon, no_kp, jabatan, COALESCE((SELECT ur.role_kod FROM user_roles ur JOIN roles r ON r.kod = ur.role_kod
                                   WHERE ur.user_id = users.id ORDER BY r.tahap DESC, ur.role_kod LIMIT 1), '')::text AS role,
                  created_at,
                  alamat, negeri_kod, bandar_kod, poskod_kod,
                  (SELECT p.poskod FROM ref_poskod p WHERE p.kod = users.poskod_kod) AS poskod
           FROM users WHERE id = $1"#,
    )
    .bind(user.id)
    .fetch_optional(&state.db)
    .await?;

    Ok(Json(row.ok_or(AppError::NotFound)?))
}

// =====================================================================
//  PATCH /api/auth/profile  — pengguna kemaskini profil sendiri
//  Field boleh ubah: nama_penuh, no_telefon, no_kp, jabatan
//  TIDAK boleh ubah: id, emel, role, status, kata_laluan (ada endpoint khas)
// =====================================================================
#[derive(Debug, Deserialize)]
pub struct UpdateProfilePayload {
    pub nama_penuh: String,
    pub no_telefon: Option<String>,
    pub no_kp: Option<String>,
    pub jabatan: Option<String>,
    #[serde(flatten)]
    pub alamat: AddressInput,
}

pub async fn update_profile(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    user: AuthUser,
    Json(p): Json<UpdateProfilePayload>,
) -> Result<Json<Value>, AppError> {
    let nama = p.nama_penuh.trim();
    if nama.len() < 3 {
        return Err(AppError::BadRequest("Nama terlalu pendek.".into()));
    }
    let no_kp = normalize_no_kp_opt(p.no_kp.as_deref())?;
    let a = address::validate(&state.db, &p.alamat).await?;

    // Kemaskini hanya field yang dibenarkan (poskod baharu dicipta dalam transaksi yang sama)
    let mut tx = state.db.begin().await?;
    address::ensure_poskod(&mut tx, &a).await?;
    let row: (String,) = sqlx::query_as(
        r#"UPDATE users SET
              nama_penuh = $1,
              no_telefon = $2,
              no_kp      = $3,
              jabatan    = $4,
              alamat     = $5,
              negeri_kod = $6,
              bandar_kod = $7,
              poskod_kod = $8,
              updated_at = NOW()
           WHERE id = $9
           RETURNING nama_penuh"#,
    )
    .bind(nama)
    .bind(p.no_telefon.as_deref())
    .bind(no_kp.as_deref())
    .bind(p.jabatan.as_deref())
    .bind(a.alamat.as_deref())
    .bind(a.negeri_kod.as_deref())
    .bind(a.bandar_kod.as_deref())
    .bind(a.poskod_kod.as_deref())
    .bind(user.id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    log_audit(
        &state.db,
        Some(user.id),
        Some(&user.nama_penuh),
        "UPDATE",
        "USER",
        Some(&format!("users/{}", user.id)),
        Some("Kemaskini profil sendiri"),
        Some(&client_ip(&headers, &addr, state.trust_proxy).to_string()),
        ua_of(&headers).as_deref(),
    )
    .await;

    Ok(Json(json!({
        "status": "ok",
        "mesej":  "Profil berjaya dikemaskini.",
        "nama_penuh": row.0,
    })))
}
