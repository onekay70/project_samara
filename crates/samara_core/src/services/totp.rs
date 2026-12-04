//! TOTP MFA — secret disimpan terenkripsi (`enc:v1:` + hex).

use std::time::{SystemTime, UNIX_EPOCH};

use totp_rs::{Algorithm, Secret, TOTP};

use crate::{
    error::AppError,
    services::crypto::{self, DOMAIN_TOTP},
};

pub fn encrypt_secret(app_secret: &[u8], plain_base32: &str) -> Result<String, AppError> {
    crypto::encrypt(DOMAIN_TOTP, app_secret, plain_base32)
}

pub fn decrypt_secret(app_secret: &[u8], stored: &str) -> Result<String, AppError> {
    crypto::decrypt(DOMAIN_TOTP, app_secret, stored)
        .map_err(|_| AppError::Internal("gagal decrypt totp_secret".into()))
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

/// Jana secret baharu + otpauth URI + QR PNG (base64, tanpa prefix data:).
pub fn generate_setup(
    app_secret: &[u8],
    account_email: &str,
    issuer: &str,
) -> Result<(String, String, String, String), AppError> {
    let raw = Secret::generate_secret();
    let base32 = raw.to_encoded().to_string();
    let totp = build_totp(&base32, account_email, issuer)?;
    let uri = totp.get_url();
    let qr_base64 = totp
        .get_qr_base64()
        .map_err(|e| AppError::Internal(format!("gagal jana QR TOTP: {e}")))?;
    let stored = encrypt_secret(app_secret, &base32)?;
    Ok((stored, base32, uri, qr_base64))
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
        let (stored, base32, uri, qr) = generate_setup(app, "sa@test.local", "SAMARA").unwrap();
        assert!(uri.contains("otpauth://"));
        assert!(!qr.is_empty());
        assert!(stored.starts_with(crypto::PREFIX));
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
