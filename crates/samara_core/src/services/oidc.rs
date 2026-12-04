//! OpenID Connect (Fasa O) — env-gated, PKCE + state + nonce.

use openidconnect::{
    core::{CoreClient, CoreProviderMetadata},
    ClientId, ClientSecret, EndpointMaybeSet, EndpointNotSet, EndpointSet, IssuerUrl, RedirectUrl,
};
use openidconnect::reqwest;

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
}

#[derive(Clone)]
pub struct OidcRuntime {
    pub settings: OidcSettings,
    pub client: OidcClient,
    pub http: reqwest::Client,
}

impl OidcSettings {
    /// Semua kosong → `None`. Empat wajib lengkap → `Some`. Campur → ralat.
    pub fn from_env() -> Result<Option<Self>, String> {
        let issuer = std::env::var("OIDC_ISSUER").unwrap_or_default();
        let client_id = std::env::var("OIDC_CLIENT_ID").unwrap_or_default();
        let client_secret = std::env::var("OIDC_CLIENT_SECRET").unwrap_or_default();
        let redirect_uri = std::env::var("OIDC_REDIRECT_URI").unwrap_or_default();
        let scopes_raw = std::env::var("OIDC_SCOPES").unwrap_or_default();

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
            vec![
                "openid".into(),
                "profile".into(),
                "email".into(),
            ]
        } else {
            scopes_raw
                .split_whitespace()
                .map(|s| s.to_string())
                .filter(|s| !s.is_empty())
                .collect()
        };

        Ok(Some(Self {
            issuer: issuer.trim().to_string(),
            client_id: client_id.trim().to_string(),
            client_secret: client_secret.trim().to_string(),
            redirect_uri: redirect_uri.trim().to_string(),
            scopes,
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
        let meta = CoreProviderMetadata::discover_async(issuer, &http)
            .await
            .map_err(|e| AppError::Internal(format!("OIDC discovery gagal: {e}")))?;

        let client = CoreClient::from_provider_metadata(
            meta,
            ClientId::new(settings.client_id.clone()),
            Some(ClientSecret::new(settings.client_secret.clone())),
        )
        .set_redirect_uri(
            RedirectUrl::new(settings.redirect_uri.clone())
                .map_err(|e| AppError::Internal(format!("OIDC_REDIRECT_URI tidak sah: {e}")))?,
        );

        Ok(Self {
            settings,
            client,
            http,
        })
    }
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
        let s = OidcSettings::from_env().unwrap().unwrap();
        assert_eq!(s.client_id, "cid");
        assert!(s.scopes.iter().any(|x| x == "openid"));
        clear_oidc_env();
    }
}
