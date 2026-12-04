//! Perlindungan CSRF peringkat 2: permintaan yang mengubah data (POST/PUT/PATCH/DELETE)
//! daripada pelayar mesti datang dari asal yang sama (atau asal yang dibenarkan).
//!
//! Peraturan:
//!  1. Jika header `Origin` ada → mesti sepadan dengan `Host` permintaan atau
//!     senarai asal dibenarkan (`ALLOWED_ORIGIN`). `Origin: null` ditolak.
//!  2. Jika tiada `Origin` tetapi ada `Sec-Fetch-Site` → mesti `same-origin` atau `none`.
//!  3. Jika kedua-duanya tiada → klien bukan pelayar (curl, skrip); dibenarkan.
//!     CSRF memerlukan pelayar, dan pelayar moden sentiasa menghantar `Origin`
//!     atau `Sec-Fetch-Site` pada permintaan merentas-asal.
//!
//! Ini melengkapi `SameSite=Lax` pada kuki sesi.

use std::sync::Arc;

use axum::{
    extract::{Request, State},
    http::{header, HeaderMap, Method},
    middleware::Next,
    response::Response,
};

use crate::error::AppError;

#[derive(Debug, Clone)]
pub struct OriginPolicy {
    allowed: Vec<String>,
}

impl OriginPolicy {
    /// `allowed` — senarai asal penuh, cth. `https://samara.gov.my`.
    pub fn new<I, S>(allowed: I) -> Arc<Self>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Arc::new(Self {
            allowed: allowed.into_iter().map(|s| normalize(s.as_ref())).collect(),
        })
    }

    /// Adakah asal ini dibenarkan untuk permintaan ke `host` ini?
    pub fn allows(&self, origin: &str, host: Option<&str>) -> bool {
        let origin = normalize(origin);
        if origin == "null" || origin.is_empty() {
            return false;
        }
        if self.allowed.contains(&origin) {
            return true;
        }
        // Asal yang sama dengan hos yang diminta (http/https sama-sama diterima
        // kerana skema sebenar mungkin ditamatkan oleh reverse proxy).
        match (authority(&origin), host) {
            (Some(a), Some(h)) => a == h.trim().to_ascii_lowercase(),
            _ => false,
        }
    }
}

fn normalize(s: &str) -> String {
    s.trim().trim_end_matches('/').to_ascii_lowercase()
}

/// `https://host:port` → `host:port`
fn authority(origin: &str) -> Option<String> {
    let rest = origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://"))?;
    if rest.is_empty() || rest.contains('/') {
        return None;
    }
    Some(rest.to_string())
}

fn is_unsafe(m: &Method) -> bool {
    matches!(
        *m,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    )
}

fn header_str<'a>(h: &'a HeaderMap, name: &str) -> Option<&'a str> {
    h.get(name).and_then(|v| v.to_str().ok())
}

pub async fn origin_check(
    State(policy): State<Arc<OriginPolicy>>,
    req: Request,
    next: Next,
) -> Result<Response, AppError> {
    if is_unsafe(req.method()) {
        let h = req.headers();
        let host = header_str(h, header::HOST.as_str());

        let ok = if let Some(origin) = header_str(h, header::ORIGIN.as_str()) {
            policy.allows(origin, host)
        } else if let Some(site) = header_str(h, "sec-fetch-site") {
            matches!(site, "same-origin" | "none")
        } else {
            true
        };

        if !ok {
            tracing::warn!(
                "CSRF: permintaan {} {} ditolak (Origin={:?}, Sec-Fetch-Site={:?}, Host={:?})",
                req.method(),
                req.uri().path(),
                header_str(h, "origin"),
                header_str(h, "sec-fetch-site"),
                host
            );
            return Err(AppError::Forbidden);
        }
    }
    Ok(next.run(req).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p() -> Arc<OriginPolicy> {
        OriginPolicy::new(["https://samara.gov.my"])
    }

    #[test]
    fn same_host_allowed() {
        assert!(p().allows("http://127.0.0.1:3500", Some("127.0.0.1:3500")));
        assert!(p().allows("https://Samara.Local", Some("samara.local")));
    }

    #[test]
    fn configured_origin_allowed() {
        assert!(p().allows("https://samara.gov.my", Some("10.0.0.5:3500")));
        assert!(p().allows("https://samara.gov.my/", Some("lain")));
    }

    #[test]
    fn foreign_and_null_rejected() {
        assert!(!p().allows("https://evil.example", Some("samara.gov.my")));
        assert!(!p().allows("null", Some("samara.gov.my")));
        assert!(!p().allows("", Some("samara.gov.my")));
        // Sub-domain / akhiran yang menyerupai
        assert!(!p().allows("https://samara.gov.my.evil.example", Some("samara.gov.my")));
        assert!(!p().allows("https://evilsamara.gov.my", Some("samara.gov.my")));
        // Port berbeza = asal berbeza
        assert!(!p().allows("http://samara.gov.my:8080", Some("samara.gov.my")));
    }

    #[test]
    fn missing_host_does_not_allow_unknown_origin() {
        assert!(!p().allows("http://anything", None));
    }
}
