//! Sitemap & robots.txt untuk portal awam.

use axum::{
    extract::State,
    http::{header, HeaderMap, HeaderValue},
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Utc};

use crate::{error::AppError, state::AppState};

fn base_url(headers: &HeaderMap) -> String {
    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("127.0.0.1:3500");
    let proto = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_else(|| {
            if host.starts_with("localhost") || host.starts_with("127.") {
                "http"
            } else {
                "https"
            }
        });
    format!("{proto}://{host}")
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// GET /sitemap.xml
pub async fn sitemap(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let base = base_url(&headers);
    let pages: Vec<(String, DateTime<Utc>)> = sqlx::query_as(
        r#"SELECT slug, updated_at FROM cms_pages
           WHERE is_published = TRUE
           ORDER BY sort_order ASC, slug ASC"#,
    )
    .fetch_all(&state.db)
    .await?;

    let static_paths = ["/", "/login", "/daftar"];
    let mut out = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
"#,
    );
    for path in static_paths {
        out.push_str(&format!(
            "  <url><loc>{}</loc><changefreq>weekly</changefreq></url>\n",
            xml_escape(&format!("{base}{path}"))
        ));
    }
    for (slug, updated) in &pages {
        out.push_str(&format!(
            "  <url><loc>{}</loc><lastmod>{}</lastmod><changefreq>monthly</changefreq></url>\n",
            xml_escape(&format!("{base}/halaman/{slug}")),
            updated.format("%Y-%m-%d"),
        ));
    }
    out.push_str("</urlset>\n");

    Ok((
        [(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/xml; charset=utf-8"),
        )],
        out,
    )
        .into_response())
}

/// GET /robots.txt
pub async fn robots(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let base = base_url(&headers);
    let extra: Option<(Option<String>,)> =
        sqlx::query_as("SELECT robots_extra FROM portal_settings WHERE id = 1")
            .fetch_optional(&state.db)
            .await?;

    let mut out = format!(
        "User-agent: *\nAllow: /\nDisallow: /admin\nDisallow: /api\nDisallow: /portal\nSitemap: {base}/sitemap.xml\n"
    );
    if let Some((Some(extra),)) = extra {
        let trimmed = extra.trim();
        if !trimmed.is_empty() {
            out.push('\n');
            out.push_str(trimmed);
            out.push('\n');
        }
    }

    Ok((
        [(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/plain; charset=utf-8"),
        )],
        out,
    )
        .into_response())
}
