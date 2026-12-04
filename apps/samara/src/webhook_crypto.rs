//! Enykripsi rahsia webhook at rest (`enc:v1:` + hex(nonce||ciphertext)).

use std::sync::atomic::{AtomicBool, Ordering};

use samara_core::{
    app::env_flag,
    services::{
        crypto::{self, DOMAIN_WEBHOOK, PREFIX},
        secrets,
    },
};

static PLAINTEXT_WARNED: AtomicBool = AtomicBool::new(false);

/// `(domain, material)` — kekalkan derivasi lama: SHA256(key) bila INTEGRATION ditetapkan;
/// fallback SHA256(`samara-webhook-v1|` ‖ captcha).
fn key_parts() -> Result<(&'static str, Vec<u8>), String> {
    if let Some(s) = secrets::env_or_file("INTEGRATION_SECRET_KEY") {
        if s.len() >= 32 {
            return Ok(("", s.into_bytes()));
        }
    }
    if env_flag("SESSION_SECURE") {
        return Err(
            "INTEGRATION_SECRET_KEY (≥32 aksara) wajib apabila SESSION_SECURE=true".into(),
        );
    }
    let cap = secrets::env_or_file("CAPTCHA_SECRET").unwrap_or_else(|| "dev-webhook-key".into());
    Ok((DOMAIN_WEBHOOK, cap.into_bytes()))
}

/// Enykripsi plaintext → `enc:v1:<hex>`.
pub fn encrypt_secret(plain: &str) -> Result<String, String> {
    let (domain, material) = key_parts()?;
    crypto::encrypt(domain, &material, plain).map_err(|e| e.to_string())
}

/// Decrypt; plaintext lama (tanpa prefiks) dikekalkan untuk compat.
pub fn decrypt_secret(stored: &str) -> Result<String, String> {
    if !stored.starts_with(PREFIX) {
        if !PLAINTEXT_WARNED.swap(true, Ordering::Relaxed) {
            tracing::warn!(
                "Webhook secret plaintext lama dikesan — putar semula secret supaya dienykripsi."
            );
        }
        return Ok(stored.to_string());
    }
    let (domain, material) = key_parts()?;
    crypto::decrypt(domain, &material, stored).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        std::env::set_var(
            "INTEGRATION_SECRET_KEY",
            "ujian-integrasi-kunci-panjang-sekurang-32",
        );
        let enc = encrypt_secret("whsec_test").unwrap();
        assert!(enc.starts_with("enc:v1:"));
        assert_eq!(decrypt_secret(&enc).unwrap(), "whsec_test");
        std::env::remove_var("INTEGRATION_SECRET_KEY");
    }
}
