use std::{
    collections::{HashMap, VecDeque},
    net::{IpAddr, SocketAddr},
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::http::HeaderMap;

/// In-memory sliding-window rate limiter (kunci bebas: IP, emel, dsb).
pub struct RateLimiter {
    buckets:      Mutex<HashMap<String, VecDeque<Instant>>>,
    max_requests: usize,
    window:       Duration,
}

impl RateLimiter {
    pub fn new(max_requests: usize, window_secs: u64) -> Self {
        Self {
            buckets:      Mutex::new(HashMap::new()),
            max_requests,
            window:       Duration::from_secs(window_secs),
        }
    }

    /// Pulangkan `true` jika dibenarkan, `false` jika melebihi had.
    pub fn check(&self, key: &str) -> bool {
        let now = Instant::now();
        let mut buckets = self.buckets.lock().expect("rate-limit lock poisoned");

        // Pembersihan berkala — buang bucket kosong
        buckets.retain(|_, q| {
            while let Some(&front) = q.front() {
                if now.duration_since(front) > self.window { q.pop_front(); } else { break; }
            }
            !q.is_empty()
        });

        let q = buckets.entry(key.to_owned()).or_default();
        if q.len() >= self.max_requests { false }
        else { q.push_back(now); true }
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
