//! OpenID Connect (Fasa O) — env-gated, PKCE + state + nonce + RP logout.

use openidconnect::{
    core::CoreClient, reqwest, ClientId, ClientSecret, EndpointMaybeSet, EndpointNotSet,
    EndpointSet, IssuerUrl, ProviderMetadataWithLogout, RedirectUrl,
};

use crate::error::AppError;

pub type OidcClient = CoreClient<
    EndpointSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointMaybeSet,
    EndpointMaybeSet,
>;

#[derive(Debug, Clone)]
pub struct OidcSettings {
    pub issuer: String,
    pub client_id: String,
    pub client_secret: String,
    pub redirect_uri: String,
    pub scopes: Vec<String>,
    /// URI selepas logout IdP (RP-initiated). Kosong = `ALLOWED_ORIGIN` + `/`.
    pub post_logout_redirect_uri: String,
}

#[derive(Clone)]
pub struct OidcRuntime {
    pub settings: OidcSettings,
    pub client: OidcClient,
    pub http: reqwest::Client,
    /// `end_session_endpoint` daripada discovery (jika IdP sokong).
    pub end_session_endpoint: Option<String>,
}

impl OidcSettings {
    /// Semua kosong → `None`. Empat wajib lengkap → `Some`. Campur → ralat.
    pub fn from_env() -> Result<Option<Self>, String> {
        let issuer = crate::services::secrets::env_or_file("OIDC_ISSUER").unwrap_or_default();
        let client_id = crate::services::secrets::env_or_file("OIDC_CLIENT_ID").unwrap_or_default();
        let client_secret =
            crate::services::secrets::env_or_file("OIDC_CLIENT_SECRET").unwrap_or_default();
        let redirect_uri =
            crate::services::secrets::env_or_file("OIDC_REDIRECT_URI").unwrap_or_default();
        let scopes_raw = std::env::var("OIDC_SCOPES").unwrap_or_default();
        let post_logout = std::env::var("OIDC_POST_LOGOUT_REDIRECT_URI").unwrap_or_default();

        let vals = [
            issuer.trim(),
            client_id.trim(),
            client_secret.trim(),
            redirect_uri.trim(),
        ];
        let any = vals.iter().any(|s| !s.is_empty());
        let all = vals.iter().all(|s| !s.is_empty());
        if !any {
            return Ok(None);
        }
        if !all {
            return Err(
                "OIDC: tetapkan SEMUA OIDC_ISSUER, OIDC_CLIENT_ID, OIDC_CLIENT_SECRET, OIDC_REDIRECT_URI — atau kosongkan semua."
                    .into(),
            );
        }

        let scopes = if scopes_raw.trim().is_empty() {
            vec!["openid".into(), "profile".into(), "email".into()]
        } else {
            scopes_raw
                .split_whitespace()
                .map(|s| s.to_string())
                .filter(|s| !s.is_empty())
                .collect()
        };

        let post_logout_redirect_uri = if post_logout.trim().is_empty() {
            // Fallback: asal app + /
            let origin = std::env::var("ALLOWED_ORIGIN")
                .unwrap_or_else(|_| "http://127.0.0.1:3500".into());
            format!("{}/", origin.trim_end_matches('/'))
        } else {
            post_logout.trim().to_string()
        };

        Ok(Some(Self {
            issuer: issuer.trim().to_string(),
            client_id: client_id.trim().to_string(),
            client_secret: client_secret.trim().to_string(),
            redirect_uri: redirect_uri.trim().to_string(),
            scopes,
            post_logout_redirect_uri,
        }))
    }
}

impl OidcRuntime {
    pub async fn discover(settings: OidcSettings) -> Result<Self, AppError> {
        let http = reqwest::ClientBuilder::new()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| AppError::Internal(format!("OIDC HTTP client: {e}")))?;

        let issuer = IssuerUrl::new(settings.issuer.clone())
            .map_err(|e| AppError::Internal(format!("OIDC_ISSUER tidak sah: {e}")))?;

        let meta = ProviderMetadataWithLogout::discover_async(issuer, &http)
            .await
            .map_err(|e| AppError::Internal(format!("OIDC discovery gagal: {e}")))?;
        let end_session_endpoint = meta
            .additional_metadata()
            .end_session_endpoint
            .as_ref()
            .map(|u| u.url().to_string());

        let client = CoreClient::from_provider_metadata(
            meta,
            ClientId::new(settings.client_id.clone()),
            Some(ClientSecret::new(settings.client_secret.clone())),
        )
        .set_redirect_uri(
            RedirectUrl::new(settings.redirect_uri.clone())
                .map_err(|e| AppError::Internal(format!("OIDC_REDIRECT_URI tidak sah: {e}")))?,
        );

        if end_session_endpoint.is_some() {
            tracing::info!("OIDC end_session_endpoint dijumpai (RP logout disokong).");
        } else {
            tracing::info!("OIDC tiada end_session_endpoint — logout lokal sahaja.");
        }

        Ok(Self {
            settings,
            client,
            http,
            end_session_endpoint,
        })
    }

    /// Bina URL RP-initiated logout (GET ke IdP).
    pub fn build_logout_url(&self, id_token_hint: &str) -> Option<String> {
        let end = self.end_session_endpoint.as_deref()?;
        let mut out = String::with_capacity(end.len() + id_token_hint.len() + 128);
        out.push_str(end);
        out.push(if end.contains('?') { '&' } else { '?' });
        out.push_str("id_token_hint=");
        out.push_str(&query_encode(id_token_hint));
        out.push_str("&client_id=");
        out.push_str(&query_encode(&self.settings.client_id));
        let post = self.settings.post_logout_redirect_uri.trim();
        if !post.is_empty() {
            out.push_str("&post_logout_redirect_uri=");
            out.push_str(&query_encode(post));
        }
        Some(out)
    }
}

fn query_encode(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                o.push(b as char);
            }
            _ => o.push_str(&format!("%{b:02X}")),
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn clear_oidc_env() {
        for k in [
            "OIDC_ISSUER",
            "OIDC_CLIENT_ID",
            "OIDC_CLIENT_SECRET",
            "OIDC_REDIRECT_URI",
            "OIDC_SCOPES",
            "OIDC_POST_LOGOUT_REDIRECT_URI",
            "ALLOWED_ORIGIN",
        ] {
            std::env::remove_var(k);
        }
    }

    #[test]
    fn from_env_empty_is_none() {
        let _g = ENV_LOCK.lock().unwrap();
        clear_oidc_env();
        assert!(OidcSettings::from_env().unwrap().is_none());
    }

    #[test]
    fn from_env_partial_errors() {
        let _g = ENV_LOCK.lock().unwrap();
        clear_oidc_env();
        std::env::set_var("OIDC_ISSUER", "https://idp.example");
        let err = OidcSettings::from_env().unwrap_err();
        assert!(err.contains("SEMUA"));
        clear_oidc_env();
    }

    #[test]
    fn from_env_full_ok_default_scopes() {
        let _g = ENV_LOCK.lock().unwrap();
        clear_oidc_env();
        std::env::set_var("OIDC_ISSUER", "https://idp.example");
        std::env::set_var("OIDC_CLIENT_ID", "cid");
        std::env::set_var("OIDC_CLIENT_SECRET", "sec");
        std::env::set_var("OIDC_REDIRECT_URI", "http://localhost/auth/oidc/callback");
        std::env::set_var("ALLOWED_ORIGIN", "http://localhost:3500");
        let s = OidcSettings::from_env().unwrap().unwrap();
        assert_eq!(s.client_id, "cid");
        assert!(s.scopes.iter().any(|x| x == "openid"));
        assert_eq!(s.post_logout_redirect_uri, "http://localhost:3500/");
        clear_oidc_env();
    }

    #[test]
    fn query_encode_jwt_safe() {
        let e = query_encode("a.b_c~-");
        assert_eq!(e, "a.b_c~-");
        assert!(query_encode("a+b").contains("%2B"));
    }
}
