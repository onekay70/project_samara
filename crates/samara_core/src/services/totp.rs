//! TOTP MFA — secret disimpan terenkripsi (`enc:v1:` + hex).

use std::time::{SystemTime, UNIX_EPOCH};

use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use rand::RngCore;
use sha2::{Digest, Sha256};
use totp_rs::{Algorithm, Secret, TOTP};

use crate::error::AppError;

const PREFIX: &str = "enc:v1:";

fn key_from_captcha(secret: &[u8]) -> [u8; 32] {
    let dig = Sha256::digest([b"samara-totp-v1|", secret].concat());
    let mut key = [0u8; 32];
    key.copy_from_slice(&dig);
    key
}

pub fn encrypt_secret(app_secret: &[u8], plain_base32: &str) -> Result<String, AppError> {
    let key = Aes256Gcm::new_from_slice(&key_from_captcha(app_secret))
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let ct = key
        .encrypt(Nonce::from_slice(&nonce_bytes), plain_base32.as_bytes())
        .map_err(|e| AppError::Internal(format!("totp encrypt: {e}")))?;
    let mut packed = Vec::with_capacity(12 + ct.len());
    packed.extend_from_slice(&nonce_bytes);
    packed.extend_from_slice(&ct);
    Ok(format!("{PREFIX}{}", hex::encode(packed)))
}

pub fn decrypt_secret(app_secret: &[u8], stored: &str) -> Result<String, AppError> {
    let hex_body = stored
        .strip_prefix(PREFIX)
        .ok_or_else(|| AppError::Internal("format totp_secret tidak sah".into()))?;
    let packed = hex::decode(hex_body).map_err(|e| AppError::Internal(e.to_string()))?;
    if packed.len() < 13 {
        return Err(AppError::Internal("totp_secret rosak".into()));
    }
    let (nonce_bytes, ct) = packed.split_at(12);
    let key = Aes256Gcm::new_from_slice(&key_from_captcha(app_secret))
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let pt = key
        .decrypt(Nonce::from_slice(nonce_bytes), ct)
        .map_err(|_| AppError::Internal("gagal decrypt totp_secret".into()))?;
    String::from_utf8(pt).map_err(|_| AppError::Internal("totp_secret bukan UTF-8".into()))
}

fn build_totp(base32: &str, account: &str, issuer: &str) -> Result<TOTP, AppError> {
    let secret = Secret::Encoded(base32.to_string())
        .to_bytes()
        .map_err(|e| AppError::Internal(format!("secret TOTP: {e}")))?;
    TOTP::new(
        Algorithm::SHA1,
        6,
        1,
        30,
        secret,
        Some(issuer.to_string()),
        account.to_string(),
    )
    .map_err(|e| AppError::Internal(format!("bina TOTP: {e}")))
}

/// Jana secret baharu + otpauth URI.
pub fn generate_setup(
    app_secret: &[u8],
    account_email: &str,
    issuer: &str,
) -> Result<(String, String, String), AppError> {
    let raw = Secret::generate_secret();
    let base32 = raw.to_encoded().to_string();
    let totp = build_totp(&base32, account_email, issuer)?;
    let uri = totp.get_url();
    let stored = encrypt_secret(app_secret, &base32)?;
    Ok((stored, base32, uri))
}

pub fn verify_code(base32: &str, code: &str) -> bool {
    let Ok(totp) = build_totp(base32, "user", "SAMARA") else {
        return false;
    };
    let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return false;
    };
    totp.check(code, now.as_secs())
}

/// Kod TOTP semasa (untuk ujian / aliran setup).
pub fn generate_code_now(base32: &str) -> Result<String, AppError> {
    let totp = build_totp(base32, "user", "SAMARA")?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(totp.generate(now.as_secs()))
}

pub fn verify_stored(app_secret: &[u8], stored: &str, code: &str) -> bool {
    let Ok(base32) = decrypt_secret(app_secret, stored) else {
        return false;
    };
    verify_code(&base32, code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypt_roundtrip_and_code() {
        let app = b"ujian-rahsia-captcha-1234567890";
        let (stored, base32, uri) = generate_setup(app, "sa@test.local", "SAMARA").unwrap();
        assert!(uri.contains("otpauth://"));
        assert!(stored.starts_with(PREFIX));
        let plain = decrypt_secret(app, &stored).unwrap();
        assert_eq!(plain, base32);
        let totp = build_totp(&base32, "sa@test.local", "SAMARA").unwrap();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let code = totp.generate(now);
        assert!(verify_stored(app, &stored, &code));
        assert!(!verify_stored(app, &stored, "000000"));
    }
}
