//! CSP langkah 2: nonce per-request + suntik ke tag `<script>` HTML.
//! `script-src` tanpa `'unsafe-inline'`; `style-src` masih `'unsafe-inline'`
//! (banyak gaya inline sedia ada).

use axum::{
    body::{Body, Bytes},
    extract::{Request, State},
    http::{header, HeaderValue},
    middleware::Next,
    response::Response,
};
use http_body_util::BodyExt;

use crate::app::{csp_policy_with_nonce, generate_csp_nonce};

/// Konfigurasi lapisan CSP (ikut `AppConfig.secure`).
#[derive(Clone, Copy, Debug)]
pub struct CspLayerConfig {
    pub secure: bool,
}

/// Had saiz badan HTML yang akan diubah suai (elak buffer fail besar).
const MAX_HTML_REWRITE_BYTES: usize = 2 * 1024 * 1024;

/// Middleware: jana nonce, tetapkan CSP, suntik `nonce=` pada `<script>` HTML.
pub async fn csp_nonce_middleware(
    State(cfg): State<CspLayerConfig>,
    req: Request,
    next: Next,
) -> Response {
    let nonce = generate_csp_nonce();
    let mut res = next.run(req).await;

    let policy = csp_policy_with_nonce(cfg.secure, &nonce);
    if let Ok(val) = HeaderValue::from_str(&policy) {
        res.headers_mut()
            .insert(header::CONTENT_SECURITY_POLICY, val);
    }

    let is_html = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|ct| ct.to_ascii_lowercase().starts_with("text/html"));

    if !is_html {
        return res;
    }

    let (parts, body) = res.into_parts();
    match collect_limited(body, MAX_HTML_REWRITE_BYTES).await {
        Ok(bytes) => {
            let original = String::from_utf8_lossy(&bytes);
            let rewritten = inject_script_nonces(&original, &nonce);
            let mut parts = parts;
            parts.headers.remove(header::CONTENT_LENGTH);
            Response::from_parts(parts, Body::from(rewritten))
        }
        Err(Some(bytes)) => {
            // Terlalu besar — jangan suntik; pulangkan badan asal.
            Response::from_parts(parts, Body::from(bytes))
        }
        Err(None) => Response::from_parts(parts, Body::empty()),
    }
}

async fn collect_limited(body: Body, max: usize) -> Result<Bytes, Option<Bytes>> {
    let collected = body.collect().await.map_err(|_| None)?;
    let bytes = collected.to_bytes();
    if bytes.len() > max {
        return Err(Some(bytes));
    }
    Ok(bytes)
}

/// Suntik `nonce="…"` pada setiap tag pembuka `<script` yang belum ada nonce.
pub fn inject_script_nonces(html: &str, nonce: &str) -> String {
    let needle = "<script";
    let mut out = String::with_capacity(html.len().saturating_add(64));
    let mut rest = html;
    while let Some(idx) = rest.find(needle) {
        out.push_str(&rest[..idx]);
        let from_tag = &rest[idx..];
        let Some(gt) = from_tag.find('>') else {
            out.push_str(from_tag);
            return out;
        };
        let open = &from_tag[..=gt];
        let open_l = open.to_ascii_lowercase();
        if open_l.contains("nonce=") {
            out.push_str(open);
        } else {
            out.push_str("<script nonce=\"");
            out.push_str(nonce);
            out.push('"');
            out.push_str(&open[needle.len()..]);
        }
        rest = &from_tag[gt + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn injects_nonce_on_inline_and_external() {
        let html = r#"<html><script src="/static/a.js"></script><script>alert(1)</script></html>"#;
        let out = inject_script_nonces(html, "abc123");
        assert!(out.contains(r#"<script nonce="abc123" src="/static/a.js">"#));
        assert!(out.contains(r#"<script nonce="abc123">alert(1)</script>"#));
    }

    #[test]
    fn preserves_existing_nonce() {
        let html = r#"<script nonce="keep">x</script>"#;
        assert_eq!(inject_script_nonces(html, "new"), html);
    }
}
