//! AES-256-GCM dikongsi (`enc:v1:` + hex(nonce12 || ciphertext)).

use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use rand::RngCore;
use sha2::{Digest, Sha256};

use crate::error::AppError;

pub const PREFIX: &str = "enc:v1:";

/// Turunkan kunci 32-bait dengan domain (cth. `samara-totp-v1|`, `samara-field-v1|`).
pub fn derive_key(domain: &str, material: &[u8]) -> [u8; 32] {
    let dig = Sha256::digest([domain.as_bytes(), material].concat());
    let mut key = [0u8; 32];
    key.copy_from_slice(&dig);
    key
}

pub fn encrypt(domain: &str, material: &[u8], plain: &str) -> Result<String, AppError> {
    let key = Aes256Gcm::new_from_slice(&derive_key(domain, material))
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let ct = key
        .encrypt(Nonce::from_slice(&nonce_bytes), plain.as_bytes())
        .map_err(|e| AppError::Internal(format!("encrypt: {e}")))?;
    let mut packed = Vec::with_capacity(12 + ct.len());
    packed.extend_from_slice(&nonce_bytes);
    packed.extend_from_slice(&ct);
    Ok(format!("{PREFIX}{}", hex::encode(packed)))
}

pub fn decrypt(domain: &str, material: &[u8], stored: &str) -> Result<String, AppError> {
    let hex_body = stored
        .strip_prefix(PREFIX)
        .ok_or_else(|| AppError::Internal("format ciphertext tidak sah".into()))?;
    let packed = hex::decode(hex_body).map_err(|e| AppError::Internal(e.to_string()))?;
    if packed.len() < 13 {
        return Err(AppError::Internal("ciphertext rosak".into()));
    }
    let (nonce_bytes, ct) = packed.split_at(12);
    let key = Aes256Gcm::new_from_slice(&derive_key(domain, material))
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let pt = key
        .decrypt(Nonce::from_slice(nonce_bytes), ct)
        .map_err(|_| AppError::Internal("gagal decrypt".into()))?;
    String::from_utf8(pt).map_err(|_| AppError::Internal("ciphertext bukan UTF-8".into()))
}

pub fn is_encrypted(stored: &str) -> bool {
    stored.starts_with(PREFIX)
}

/// Kunci medan: `FIELD_ENCRYPTION_KEY` → `INTEGRATION_SECRET_KEY` → material fallback.
pub fn field_key_material(fallback: &[u8]) -> Vec<u8> {
    for name in ["FIELD_ENCRYPTION_KEY", "INTEGRATION_SECRET_KEY"] {
        if let Some(k) = crate::services::secrets::env_or_file(name) {
            if k.len() >= 32 {
                return k.into_bytes();
            }
        }
    }
    fallback.to_vec()
}

pub const DOMAIN_TOTP: &str = "samara-totp-v1|";
pub const DOMAIN_FIELD: &str = "samara-field-v1|";
pub const DOMAIN_WEBHOOK: &str = "samara-webhook-v1|";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_field() {
        let key = b"ujian-kunci-medan-panjang-sekurang-32!!";
        let enc = encrypt(DOMAIN_FIELD, key, "IC-900101-14-5678").unwrap();
        assert!(enc.starts_with(PREFIX));
        assert_eq!(
            decrypt(DOMAIN_FIELD, key, &enc).unwrap(),
            "IC-900101-14-5678"
        );
    }
}
