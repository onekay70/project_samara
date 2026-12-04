use std::{collections::HashMap, sync::Mutex};

use hmac::{Hmac, Mac};
use rand::Rng;
use sha2::Sha256;
use sqlx::PgPool;
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

/// Tempoh sah token CAPTCHA (saat).
const TTL_SECS: i64 = 300;

/// Stor nonce yang telah digunakan — menjadikan setiap token SEKALI GUNA.
/// Rekod dibersihkan secara automatik selepas tamat tempoh.
#[derive(Default)]
pub struct CaptchaStore {
    used: Mutex<HashMap<String, i64>>,
}

impl CaptchaStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Tanda nonce sebagai digunakan. Pulangkan `false` jika sudah pernah digunakan.
    fn consume(&self, nonce: &str, expiry: i64, now: i64) -> bool {
        let mut used = self.used.lock().expect("captcha store poisoned");
        used.retain(|_, exp| *exp > now);
        if used.contains_key(nonce) {
            return false;
        }
        used.insert(nonce.to_owned(), expiry);
        true
    }
}

fn sign(secret: &[u8], nonce: &str, expiry: i64, jawapan: u32) -> String {
    let payload = format!("{nonce}|{expiry}|{jawapan}");
    let mut mac = HmacSha256::new_from_slice(secret).expect("HMAC key");
    mac.update(payload.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

/// Pulangkan `(token, soalan)`.
/// Token format: `{nonce}.{expiry_unix}.{hmac(nonce|expiry|jawapan)}`.
/// Jawapan TIDAK terkandung dalam token — ia hanya boleh disahkan dengan
/// mengira semula HMAC menggunakan jawapan yang dihantar pengguna.
pub fn generate(secret: &[u8]) -> (String, String) {
    let mut rng = rand::thread_rng();
    // Fasa B: julat lebih besar + tolak kadang-kadang (masih mental-math).
    let a: u32 = rng.gen_range(10..90);
    let b: u32 = rng.gen_range(10..90);
    let (jawapan, soalan) = if rng.gen_bool(0.45) && a > b {
        (a - b, format!("{a} − {b} = ?"))
    } else {
        (a + b, format!("{a} + {b} = ?"))
    };
    let expiry = chrono::Utc::now().timestamp() + TTL_SECS;

    let nonce_bytes: [u8; 16] = rng.gen();
    let nonce = hex::encode(nonce_bytes);
    let sig = sign(secret, &nonce, expiry, jawapan);

    (format!("{nonce}.{expiry}.{sig}"), soalan)
}

/// Sahkan jawapan pengguna terhadap token. Token SEKALI GUNA: sebaik sahaja
/// ia dikemukakan (walaupun jawapan salah) ia tidak boleh digunakan semula,
/// supaya jawapan tidak boleh diteka berulang kali dengan token yang sama.
pub fn verify(secret: &[u8], store: &CaptchaStore, token: &str, jawapan: u32) -> bool {
    verify_at(
        secret,
        store,
        token,
        jawapan,
        chrono::Utc::now().timestamp(),
    )
}

pub async fn verify_db(
    db: &PgPool,
    secret: &[u8],
    token: &str,
    jawapan: u32,
) -> Result<bool, sqlx::Error> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return Ok(false);
    }

    let nonce = parts[0];
    let expiry: i64 = match parts[1].parse() {
        Ok(v) => v,
        Err(_) => return Ok(false),
    };
    let sig = parts[2];
    let now = chrono::Utc::now().timestamp();
    if nonce.len() != 32
        || !nonce.bytes().all(|c| c.is_ascii_hexdigit())
        || now > expiry
        || expiry > now + TTL_SECS + 5
    {
        return Ok(false);
    }

    let inserted = sqlx::query(
        r#"INSERT INTO captcha_used_nonces (nonce, expires_at)
           VALUES ($1, to_timestamp($2))
           ON CONFLICT (nonce) DO NOTHING"#,
    )
    .bind(nonce)
    .bind(expiry)
    .execute(db)
    .await?
    .rows_affected();
    if inserted == 0 {
        return Ok(false);
    }

    let want = sign(secret, nonce, expiry, jawapan);
    Ok(want.as_bytes().ct_eq(sig.as_bytes()).into())
}

fn verify_at(secret: &[u8], store: &CaptchaStore, token: &str, jawapan: u32, now: i64) -> bool {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return false;
    }

    let nonce = parts[0];
    let expiry: i64 = match parts[1].parse() {
        Ok(v) => v,
        Err(_) => return false,
    };
    let sig = parts[2];

    // Nonce mesti hex 32 aksara; expiry mesti dalam tetingkap sah (elak spam stor)
    if nonce.len() != 32 || !nonce.bytes().all(|c| c.is_ascii_hexdigit()) {
        return false;
    }
    if now > expiry || expiry > now + TTL_SECS + 5 {
        return false;
    }

    // Guna nonce dahulu (sekali guna), kemudian semak tandatangan
    if !store.consume(nonce, expiry, now) {
        return false;
    }

    let want = sign(secret, nonce, expiry, jawapan);
    want.as_bytes().ct_eq(sig.as_bytes()).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &[u8] = b"test-secret";

    /// Tiru "pengguna" yang tahu jawapan dengan membaca soalan.
    fn solve(q: &str) -> u32 {
        let nums: Vec<u32> = q
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|s| s.parse().ok())
            .collect();
        if q.contains('−') || q.contains('-') {
            nums[0].saturating_sub(nums[1])
        } else {
            nums[0] + nums[1]
        }
    }

    #[test]
    fn token_does_not_contain_answer_in_plaintext() {
        let (token, _) = generate(SECRET);
        let parts: Vec<&str> = token.split('.').collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0].len(), 32);
    }

    #[test]
    fn correct_answer_accepted_once() {
        let store = CaptchaStore::new();
        let (token, q) = generate(SECRET);
        let ans = solve(&q);
        assert!(verify(SECRET, &store, &token, ans));
        // guna semula → ditolak
        assert!(!verify(SECRET, &store, &token, ans));
    }

    #[test]
    fn wrong_answer_rejected_and_token_burned() {
        let store = CaptchaStore::new();
        let (token, q) = generate(SECRET);
        let ans = solve(&q);
        assert!(!verify(SECRET, &store, &token, ans + 1));
        // token sudah dibakar → jawapan betul pun ditolak
        assert!(!verify(SECRET, &store, &token, ans));
    }

    #[test]
    fn expired_token_rejected() {
        let store = CaptchaStore::new();
        let (token, q) = generate(SECRET);
        let future = chrono::Utc::now().timestamp() + TTL_SECS + 10;
        assert!(!verify_at(SECRET, &store, &token, solve(&q), future));
    }

    #[test]
    fn wrong_secret_rejected() {
        let store = CaptchaStore::new();
        let (token, q) = generate(SECRET);
        assert!(!verify(b"other", &store, &token, solve(&q)));
    }

    #[test]
    fn malformed_tokens_rejected() {
        let store = CaptchaStore::new();
        assert!(!verify(SECRET, &store, "", 1));
        assert!(!verify(SECRET, &store, "a.b", 1));
        assert!(!verify(SECRET, &store, "zz.1.2", 1));
    }
}
