//! Metrik proses ringkas (format Prometheus text) — tanpa crate berat.

use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Default)]
pub struct ProcessMetrics {
    pub http_requests: AtomicU64,
    pub logins_ok: AtomicU64,
    pub logins_fail: AtomicU64,
    pub oidc_logins: AtomicU64,
}

impl ProcessMetrics {
    pub fn inc_http(&self) {
        self.http_requests.fetch_add(1, Ordering::Relaxed);
    }
    pub fn inc_login_ok(&self) {
        self.logins_ok.fetch_add(1, Ordering::Relaxed);
    }
    pub fn inc_login_fail(&self) {
        self.logins_fail.fetch_add(1, Ordering::Relaxed);
    }
    pub fn inc_oidc_login(&self) {
        self.oidc_logins.fetch_add(1, Ordering::Relaxed);
    }

    pub fn render_prometheus(&self, engine: &str) -> String {
        let req = self.http_requests.load(Ordering::Relaxed);
        let ok = self.logins_ok.load(Ordering::Relaxed);
        let fail = self.logins_fail.load(Ordering::Relaxed);
        let oidc = self.oidc_logins.load(Ordering::Relaxed);
        format!(
            "# HELP samara_http_requests_total Jumlah permintaan HTTP (aproks. track_visitor).\n\
             # TYPE samara_http_requests_total counter\n\
             samara_http_requests_total {req}\n\
             # HELP samara_logins_ok_total Log masuk berjaya.\n\
             # TYPE samara_logins_ok_total counter\n\
             samara_logins_ok_total {ok}\n\
             # HELP samara_logins_fail_total Log masuk gagal.\n\
             # TYPE samara_logins_fail_total counter\n\
             samara_logins_fail_total {fail}\n\
             # HELP samara_oidc_logins_total Log masuk melalui OIDC.\n\
             # TYPE samara_oidc_logins_total counter\n\
             samara_oidc_logins_total {oidc}\n\
             # HELP samara_info Maklumat enjin.\n\
             # TYPE samara_info gauge\n\
             samara_info{{engine=\"{engine}\"}} 1\n"
        )
    }
}
