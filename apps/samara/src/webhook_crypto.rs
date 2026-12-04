//! Enykripsi rahsia webhook at rest (`enc:v1:` + hex(nonce||ciphertext)).

use std::sync::atomic::{AtomicBool, Ordering};

use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use rand::RngCore;
use sha2::{Digest, Sha256};

use samara_core::app::env_flag;

const PREFIX: &str = "enc:v1:";
static PLAINTEXT_WARNED: AtomicBool = AtomicBool::new(false);

fn key_bytes() -> Result<[u8; 32], String> {
    if let Ok(s) = std::env::var("INTEGRATION_SECRET_KEY") {
        if s.len() >= 32 {
            let dig = Sha256::digest(s.as_bytes());
            let mut key = [0u8; 32];
            key.copy_from_slice(&dig);
            return Ok(key);
        }
    }
    if env_flag("SESSION_SECURE") {
        return Err("INTEGRATION_SECRET_KEY (≥32 aksara) wajib apabila SESSION_SECURE=true".into());
    }
    let cap = std::env::var("CAPTCHA_SECRET").unwrap_or_else(|_| "dev-webhook-key".into());
    let dig = Sha256::digest(format!("samara-webhook-v1|{cap}").as_bytes());
    let mut key = [0u8; 32];
    key.copy_from_slice(&dig);
    Ok(key)
}

/// Enykripsi plaintext → `enc:v1:<hex>`.
pub fn encrypt_secret(plain: &str) -> Result<String, String> {
    let key = Aes256Gcm::new_from_slice(&key_bytes()?).map_err(|e| e.to_string())?;
    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ct = key
        .encrypt(nonce, plain.as_bytes())
        .map_err(|e| format!("encrypt webhook secret: {e}"))?;
    let mut packed = Vec::with_capacity(12 + ct.len());
    packed.extend_from_slice(&nonce_bytes);
    packed.extend_from_slice(&ct);
    Ok(format!("{PREFIX}{}", hex::encode(packed)))
}

/// Decrypt; plaintext lama (tanpa prefiks) dikekalkan untuk compat.
pub fn decrypt_secret(stored: &str) -> Result<String, String> {
    let Some(hex_body) = stored.strip_prefix(PREFIX) else {
        if !PLAINTEXT_WARNED.swap(true, Ordering::Relaxed) {
            tracing::warn!(
                "Webhook secret plaintext lama dikesan — putar semula secret supaya dienykripsi."
            );
        }
        return Ok(stored.to_string());
    };
    let packed = hex::decode(hex_body).map_err(|e| format!("webhook secret hex: {e}"))?;
    if packed.len() < 13 {
        return Err("webhook secret terenkripsi rosak".into());
    }
    let (nonce_bytes, ct) = packed.split_at(12);
    let key = Aes256Gcm::new_from_slice(&key_bytes()?).map_err(|e| e.to_string())?;
    let nonce = Nonce::from_slice(nonce_bytes);
    let pt = key
        .decrypt(nonce, ct)
        .map_err(|_| "gagal decrypt webhook secret".to_string())?;
    String::from_utf8(pt).map_err(|_| "webhook secret bukan UTF-8".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        std::env::set_var(
            "INTEGRATION_SECRET_KEY",
            "ujian-kunci-integrasi-panjang-32++",
        );
        std::env::set_var("SESSION_SECURE", "false");
        let enc = encrypt_secret("rahsia-webhook").unwrap();
        assert!(enc.starts_with(PREFIX));
        assert_eq!(decrypt_secret(&enc).unwrap(), "rahsia-webhook");
        assert_eq!(decrypt_secret("plaintext-lama").unwrap(), "plaintext-lama");
    }
}
