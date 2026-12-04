use std::{
    collections::{HashMap, VecDeque},
    net::{IpAddr, SocketAddr},
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::http::HeaderMap;
use sha2::{Digest, Sha256};
use sqlx::PgPool;

/// In-memory sliding-window rate limiter (kunci bebas: IP, emel, dsb).
pub struct RateLimiter {
    buckets: Mutex<HashMap<String, VecDeque<Instant>>>,
    max_requests: usize,
    window: Duration,
}

impl RateLimiter {
    pub fn new(max_requests: usize, window_secs: u64) -> Self {
        Self {
            buckets: Mutex::new(HashMap::new()),
            max_requests,
            window: Duration::from_secs(window_secs),
        }
    }

    /// Pulangkan `true` jika dibenarkan, `false` jika melebihi had.
    pub fn check(&self, key: &str) -> bool {
        let now = Instant::now();
        let mut buckets = self.buckets.lock().expect("rate-limit lock poisoned");

        // Pembersihan berkala — buang bucket kosong
        buckets.retain(|_, q| {
            while let Some(&front) = q.front() {
                if now.duration_since(front) > self.window {
                    q.pop_front();
                } else {
                    break;
                }
            }
            !q.is_empty()
        });

        let q = buckets.entry(key.to_owned()).or_default();
        if q.len() >= self.max_requests {
            false
        } else {
            q.push_back(now);
            true
        }
    }

    pub async fn check_shared(
        &self,
        db: &PgPool,
        namespace: &str,
        key: &str,
    ) -> Result<bool, sqlx::Error> {
        let key_hash = hex::encode(Sha256::digest(key.as_bytes()));
        let lock_key = format!("{namespace}:{key_hash}");
        let window_secs = self.window.as_secs() as i64;
        let mut tx = db.begin().await?;

        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
            .bind(lock_key)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            r#"DELETE FROM request_rate_limits
               WHERE namespace = $1 AND key_hash = $2
                 AND occurred_at <= NOW() - ($3::double precision * INTERVAL '1 second')"#,
        )
        .bind(namespace)
        .bind(&key_hash)
        .bind(window_secs)
        .execute(&mut *tx)
        .await?;

        let (count,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM request_rate_limits WHERE namespace = $1 AND key_hash = $2",
        )
        .bind(namespace)
        .bind(&key_hash)
        .fetch_one(&mut *tx)
        .await?;

        if count >= self.max_requests as i64 {
            tx.commit().await?;
            return Ok(false);
        }

        sqlx::query("INSERT INTO request_rate_limits (namespace, key_hash) VALUES ($1, $2)")
            .bind(namespace)
            .bind(key_hash)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(true)
    }

    pub fn spawn_cleanup(pool: PgPool, every: Duration) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(every);
            loop {
                tick.tick().await;
                if let Err(e) = sqlx::query(
                    "DELETE FROM request_rate_limits WHERE occurred_at <= NOW() - INTERVAL '1 hour'",
                )
                .execute(&pool)
                .await
                {
                    tracing::warn!("Gagal bersihkan rekod rate-limit: {e}");
                }
                if let Err(e) =
                    sqlx::query("DELETE FROM captcha_used_nonces WHERE expires_at <= NOW()")
                        .execute(&pool)
                        .await
                {
                    tracing::warn!("Gagal bersihkan nonce CAPTCHA: {e}");
                }
            }
        })
    }
}

/// IP klien sebenar.
/// - `trust_proxy = false` → guna alamat socket (selamat secara lalai).
/// - `trust_proxy = true`  → guna `X-Forwarded-For` (entri paling kanan yang
///   ditambah oleh proxy dipercayai), jatuh balik ke alamat socket.
pub fn client_ip(headers: &HeaderMap, addr: &SocketAddr, trust_proxy: bool) -> IpAddr {
    if trust_proxy {
        if let Some(ip) = headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit(',').next())
            .and_then(|s| s.trim().parse::<IpAddr>().ok())
        {
            return ip;
        }
    }
    addr.ip()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_after_limit() {
        let rl = RateLimiter::new(2, 60);
        assert!(rl.check("a"));
        assert!(rl.check("a"));
        assert!(!rl.check("a"));
        assert!(rl.check("b"));
    }

    #[test]
    fn xff_ignored_unless_trusted() {
        let mut h = HeaderMap::new();
        h.insert("x-forwarded-for", "1.2.3.4, 5.6.7.8".parse().unwrap());
        let addr: SocketAddr = "9.9.9.9:1000".parse().unwrap();
        assert_eq!(client_ip(&h, &addr, false).to_string(), "9.9.9.9");
        assert_eq!(client_ip(&h, &addr, true).to_string(), "5.6.7.8");
    }
}
