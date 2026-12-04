//! Utiliti validasi & sanitasi input (URL, No. KP, HTML).

use crate::error::AppError;

/// Normalkan No. Kad Pengenalan kepada 12 digit (buang `-` dan ruang).
pub fn normalize_no_kp(raw: &str) -> Result<String, AppError> {
    let digits: String = raw
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    if digits.len() != 12 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::BadRequest(
            "No. Kad Pengenalan mesti 12 digit (cth. 900101-14-5566).".into(),
        ));
    }
    Ok(digits)
}

/// Versi pilihan: input kosong → `None`, selainnya mesti sah.
pub fn normalize_no_kp_opt(raw: Option<&str>) -> Result<Option<String>, AppError> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => normalize_no_kp(s).map(Some),
        None => Ok(None),
    }
}

/// Topeng No. KP: `901234145566` → `******-**-5566`.
pub fn mask_no_kp(no_kp: &str) -> String {
    let digits: String = no_kp.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 4 {
        return "******".into();
    }
    format!("******-**-{}", &digits[digits.len() - 4..])
}

/// URL selamat untuk dijadikan `href`:
/// - laluan dalaman `/...` (BUKAN `//host` atau `/\host`), atau
/// - `http://` / `https://` sahaja.
///
/// Menolak `javascript:`, `data:`, `vbscript:`, aksara kawalan dan ruang.
pub fn is_safe_url(url: &str) -> bool {
    let u = url.trim();
    if u.is_empty() || u.len() > 2048 {
        return false;
    }
    if u.chars()
        .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return false;
    }

    if u.starts_with('/') {
        return !u.starts_with("//");
    }
    let lower = u.to_ascii_lowercase();
    (lower.starts_with("http://") && lower.len() > 7)
        || (lower.starts_with("https://") && lower.len() > 8)
}

/// Validasi URL — pulangkan versi trim atau ralat.
pub fn validate_url(url: &str) -> Result<String, AppError> {
    if is_safe_url(url) {
        Ok(url.trim().to_owned())
    } else {
        Err(AppError::BadRequest(
            "URL tidak sah. Guna laluan dalaman (/halaman) atau http(s)://.".into(),
        ))
    }
}

/// URL awam untuk lampiran/fail (bukan laluan relatif dalaman).
///
/// - `https://…` sentiasa dibenarkan (host wajib).
/// - `http://…` hanya jika `allow_http_local` dan host ialah loopback.
/// - Tolak `javascript:`, `data:`, `vbscript:`, dan skema lain.
pub fn validate_public_url(url: &str, allow_http_local: bool) -> Result<String, AppError> {
    let u = url.trim();
    if u.is_empty() {
        return Err(AppError::BadRequest("URL kosong.".into()));
    }
    if u.len() > 2048 {
        return Err(AppError::BadRequest("URL terlalu panjang.".into()));
    }
    if u.chars()
        .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return Err(AppError::BadRequest(
            "URL mengandungi aksara tidak sah.".into(),
        ));
    }
    let lower = u.to_ascii_lowercase();
    if lower.starts_with("javascript:")
        || lower.starts_with("data:")
        || lower.starts_with("vbscript:")
    {
        return Err(AppError::BadRequest("Skema URL tidak dibenarkan.".into()));
    }

    let (scheme, rest) = if let Some(r) = lower.strip_prefix("https://") {
        ("https", r)
    } else if let Some(r) = lower.strip_prefix("http://") {
        ("http", r)
    } else {
        return Err(AppError::BadRequest(
            "URL lampiran mesti http(s):// sahaja.".into(),
        ));
    };
    if rest.is_empty() || rest.starts_with('/') {
        return Err(AppError::BadRequest("URL tanpa host tidak sah.".into()));
    }
    let host = rest.split(['/', '?', '#', ':']).next().unwrap_or("");
    if host.is_empty() {
        return Err(AppError::BadRequest("Host URL tidak sah.".into()));
    }
    if scheme == "http" {
        if !allow_http_local {
            return Err(AppError::BadRequest(
                "Dalam mod HTTPS, URL lampiran mesti https:// sahaja.".into(),
            ));
        }
        let loopback =
            host == "localhost" || host == "127.0.0.1" || host == "[::1]" || host == "::1";
        if !loopback {
            return Err(AppError::BadRequest(
                "http:// hanya dibenarkan ke host loopback dalam mod pembangunan.".into(),
            ));
        }
    }
    Ok(u.to_owned())
}

/// Versi pilihan: kosong → `None`.
pub fn validate_public_url_opt(
    raw: Option<&str>,
    allow_http_local: bool,
) -> Result<Option<String>, AppError> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => validate_public_url(s, allow_http_local).map(Some),
        None => Ok(None),
    }
}

const RESERVED_SLUGS: &[&str] = &[
    "login",
    "daftar",
    "admin",
    "api",
    "static",
    "app-static",
    "docs-api",
    "portal",
    "dashboard",
    "health",
    "halaman",
    "sitemap.xml",
    "robots.txt",
    "kemaskini-kata-laluan",
    "lupa-kata-laluan",
];

/// Slug CMS: `a-z0-9-` sahaja, 2–80 aksara, bukan reserved.
pub fn validate_slug(raw: &str) -> Result<String, AppError> {
    let s = raw.trim().to_ascii_lowercase();
    if s.len() < 2 || s.len() > 80 {
        return Err(AppError::BadRequest("Slug mesti 2–80 aksara.".into()));
    }
    if !s
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(AppError::BadRequest(
            "Slug hanya huruf kecil, digit dan tanda sempang.".into(),
        ));
    }
    if s.starts_with('-') || s.ends_with('-') || s.contains("--") {
        return Err(AppError::BadRequest("Format slug tidak sah.".into()));
    }
    if RESERVED_SLUGS.contains(&s.as_str()) {
        return Err(AppError::BadRequest(format!(
            "Slug `{s}` dilindungi sistem."
        )));
    }
    Ok(s)
}

/// Escape aksara khas HTML (untuk input pengguna yang dimasukkan ke templat emel).
pub fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_kp_normalized() {
        assert_eq!(normalize_no_kp("900101-14-5566").unwrap(), "900101145566");
        assert_eq!(normalize_no_kp(" 900101 14 5566 ").unwrap(), "900101145566");
        assert!(normalize_no_kp("12345").is_err());
        assert!(normalize_no_kp("90010114556a").is_err());
        assert_eq!(normalize_no_kp_opt(Some("  ")).unwrap(), None);
        assert_eq!(normalize_no_kp_opt(None).unwrap(), None);
    }

    #[test]
    fn no_kp_masked() {
        assert_eq!(mask_no_kp("900101145566"), "******-**-5566");
        assert_eq!(mask_no_kp("12"), "******");
    }

    #[test]
    fn safe_urls_accepted() {
        for u in [
            "/daftar",
            "/a/b?x=1#y",
            "http://example.com",
            "https://example.com/p",
        ] {
            assert!(is_safe_url(u), "{u} patut dibenarkan");
        }
    }

    #[test]
    fn unsafe_urls_rejected() {
        for u in [
            "",
            "javascript:alert(1)",
            "JaVaScRiPt:alert(1)",
            " javascript:alert(1)",
            "data:text/html,<script>",
            "vbscript:x",
            "//evil.com",
            "/\\evil.com",
            "ftp://x",
            "http://",
            "https://",
            "/a b",
            "/a\nb",
            "daftar",
        ] {
            assert!(!is_safe_url(u), "{u:?} patut ditolak");
        }
    }

    #[test]
    fn html_escaped() {
        assert_eq!(
            escape_html(r#"<b onclick="x">&'"#),
            "&lt;b onclick=&quot;x&quot;&gt;&amp;&#39;"
        );
    }

    #[test]
    fn slug_rules() {
        assert_eq!(validate_slug("Tentang-Kami").unwrap(), "tentang-kami");
        assert!(validate_slug("a").is_err());
        assert!(validate_slug("-bad").is_err());
        assert!(validate_slug("bad--x").is_err());
        assert!(validate_slug("login").is_err());
        assert!(validate_slug("Hello World").is_err());
    }

    #[test]
    fn public_url_rules() {
        assert!(validate_public_url("https://example.com/a.pdf", false).is_ok());
        assert!(validate_public_url("javascript:alert(1)", false).is_err());
        assert!(validate_public_url("http://evil.com/x", false).is_err());
        assert!(validate_public_url("http://evil.com/x", true).is_err());
        assert!(validate_public_url("http://127.0.0.1/x", true).is_ok());
        assert!(validate_public_url("http://localhost/x", true).is_ok());
        assert!(validate_public_url_opt(Some("  "), true).unwrap().is_none());
    }
}
