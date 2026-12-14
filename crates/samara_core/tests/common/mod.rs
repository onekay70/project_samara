//! Utiliti ujian integrasi: aplikasi sebenar (`build_app`) + DB ujian yang
//! diasingkan (`#[sqlx::test]`) + klien HTTP dengan cookie jar.
#![allow(dead_code)]

use std::{collections::HashMap, net::SocketAddr, sync::Arc};

use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{header, HeaderMap, Method, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use samara_core::{
    app::{build_app, AppConfig, DEFAULT_APP_NAME, DEFAULT_SESSION_COOKIE},
    handlers::auth::hash_password_async,
    middleware::rate_limit::RateLimiter,
    services::{modules::ModuleFlags, MailJob, Mailer},
    state::AppState,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use tokio::sync::{broadcast, mpsc};
use tower::ServiceExt;
use uuid::Uuid;

/// Kata laluan kukuh yang digunakan oleh pengguna ujian.
pub const STRONG_PW: &str = "Ujian#Kukuh2026!";

/// Had kadar. `generous()` = tidak mengganggu ujian lain.
pub struct Limits {
    pub login: (usize, u64),
    pub daftar: (usize, u64),
    pub forgot: (usize, u64),
    pub forgot_email: (usize, u64),
    pub change_pw: (usize, u64),
}

impl Limits {
    pub fn generous() -> Self {
        let g = (10_000, 60);
        Self {
            login: g,
            daftar: g,
            forgot: g,
            forgot_email: g,
            change_pw: g,
        }
    }
    /// Had sebenar seperti dalam `main.rs`.
    pub fn production() -> Self {
        Self {
            login: (10, 60),
            daftar: (5, 60),
            forgot: (5, 600),
            forgot_email: (3, 3600),
            change_pw: (5, 600),
        }
    }
}

pub struct TestApp {
    pub router: Router,
    pub db: PgPool,
    pub secret: Arc<Vec<u8>>,
    mail_rx: mpsc::Receiver<MailJob>,
}

impl TestApp {
    pub fn new(db: PgPool) -> Self {
        Self::with_limits(db, Limits::generous())
    }

    pub fn with_limits(db: PgPool, l: Limits) -> Self {
        Self::with_extra(
            db,
            l,
            Router::new(),
            ModuleFlags::empty(),
            Vec::new(),
            false,
        )
    }

    /// Aplikasi dengan MFA wajib untuk peranan tersenarai.
    pub fn with_mfa_enforce(db: PgPool, roles: Vec<String>) -> Self {
        Self::with_extra(
            db,
            Limits::generous(),
            Router::new(),
            ModuleFlags::empty(),
            roles,
            false,
        )
    }

    pub fn with_dual_control(db: PgPool) -> Self {
        Self::with_extra(
            db,
            Limits::generous(),
            Router::new(),
            ModuleFlags::empty(),
            Vec::new(),
            true,
        )
    }

    /// Aplikasi ujian dengan router modul tambahan + bendera modul.
    pub fn with_extra(
        db: PgPool,
        l: Limits,
        extra: Router<AppState>,
        modules: ModuleFlags,
        mfa_enforce_roles: Vec<String>,
        dual_control: bool,
    ) -> Self {
        let (mail_tx, mail_rx) = mpsc::channel::<MailJob>(64);
        let (notif_tx, _) = broadcast::channel(16);
        let secret = Arc::new(b"ujian-rahsia-captcha-1234567890".to_vec());

        let state = AppState {
            db: db.clone(),
            login_limiter: Arc::new(RateLimiter::new(l.login.0, l.login.1)),
            daftar_limiter: Arc::new(RateLimiter::new(l.daftar.0, l.daftar.1)),
            forgot_limiter: Arc::new(RateLimiter::new(l.forgot.0, l.forgot.1)),
            forgot_email_limiter: Arc::new(RateLimiter::new(l.forgot_email.0, l.forgot_email.1)),
            change_pw_limiter: Arc::new(RateLimiter::new(l.change_pw.0, l.change_pw.1)),
            captcha_limiter: Arc::new(RateLimiter::new(10_000, 60)),
            mailer: Mailer::from_sender(mail_tx),
            notif_tx,
            captcha_secret: secret.clone(),
            trust_proxy: false,
            app_name: DEFAULT_APP_NAME.into(),
            modules,
            oidc: None,
            mfa_enforce_roles: Arc::new(mfa_enforce_roles),
            metrics: Arc::new(samara_core::services::metrics::ProcessMetrics::default()),
            metrics_public: false,
            dual_control,
        };
        let cfg = AppConfig {
            secure: false,
            allowed_origin: "http://localhost".into(),
            app_name: DEFAULT_APP_NAME.into(),
            session_cookie: DEFAULT_SESSION_COOKIE.into(),
        };
        let router = build_app(state, &cfg, extra).expect("build_app");
        Self {
            router,
            db,
            secret,
            mail_rx,
        }
    }

    /// Simulasi restart server: aplikasi baharu (memori kosong: CAPTCHA, had kadar)
    /// di atas DB yang sama. Sesi hanya akan kekal jika disimpan dalam DB.
    pub fn restart(&self) -> TestApp {
        Self::with_limits(self.db.clone(), Limits::generous())
    }

    /// Klien baharu (cookie jar kosong) dari IP ujian.
    pub fn client(&self) -> Client {
        Client {
            router: self.router.clone(),
            cookies: HashMap::new(),
            addr: "10.0.0.1:50000".parse().unwrap(),
        }
    }

    /// Emel terakhir yang dihantar (jika ada).
    pub fn take_mail(&mut self) -> Option<MailJob> {
        self.mail_rx.try_recv().ok()
    }

    /// Cipta pengguna terus dalam DB dengan role tertentu.
    pub async fn make_user(&self, emel: &str, pw: &str, role: &str, must_change: bool) -> Uuid {
        let hash = hash_password_async(pw.to_string()).await.unwrap();
        let (id,): (Uuid,) = sqlx::query_as(
            "INSERT INTO users (nama_penuh, emel, kata_laluan_hash, status, require_password_change)
             VALUES ($1, $2, $3, 'AKTIF', $4) RETURNING id")
            .bind(format!("Pengguna {emel}")).bind(emel).bind(hash).bind(must_change)
            .fetch_one(&self.db).await.unwrap();
        sqlx::query("INSERT INTO user_roles (user_id, role_kod) VALUES ($1, $2)")
            .bind(id)
            .bind(role)
            .execute(&self.db)
            .await
            .unwrap();
        id
    }

    /// Log masuk sebagai pengguna (dengan CAPTCHA yang diselesaikan). Pulangkan klien + respons.
    pub async fn login_as(&self, emel: &str, pw: &str) -> (Client, Resp) {
        let mut c = self.client();
        let r = c.login(emel, pw).await;
        (c, r)
    }

    /// Cipta + log masuk (sesi sah, tanpa keperluan tukar kata laluan).
    pub async fn logged_in(&self, emel: &str, role: &str) -> Client {
        self.make_user(emel, STRONG_PW, role, false).await;
        let (c, r) = self.login_as(emel, STRONG_PW).await;
        assert_eq!(
            r.status,
            StatusCode::OK,
            "log masuk ujian gagal: {}",
            r.json
        );
        c
    }

    /// Tambah kebenaran pada peranan (cth. `{kod}.lulus` untuk pelulus).
    pub async fn grant_role_perm(&self, role: &str, perm: &str) {
        sqlx::query(
            "UPDATE roles SET kebenaran = array_append(kebenaran, $1)
             WHERE kod = $2 AND NOT ($1 = ANY(kebenaran))",
        )
        .bind(perm)
        .bind(role)
        .execute(&self.db)
        .await
        .unwrap();
    }

    /// Tetapkan `users.jabatan` (skop Fasa N). `None` / kosong = tiada unit.
    pub async fn set_jabatan(&self, emel: &str, jabatan: Option<&str>) {
        sqlx::query("UPDATE users SET jabatan = $1 WHERE emel = $2")
            .bind(jabatan)
            .bind(emel)
            .execute(&self.db)
            .await
            .unwrap();
    }
}

pub struct Resp {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub json: Value,
    pub text: String,
}

impl Resp {
    pub fn ralat(&self) -> &str {
        self.json["ralat"].as_str().unwrap_or("")
    }
}

pub struct Client {
    router: Router,
    cookies: HashMap<String, String>,
    pub addr: SocketAddr,
}

impl Client {
    /// Nilai cookie semasa (cth. `samara.sid`).
    pub fn cookie(&self, name: &str) -> Option<String> {
        self.cookies.get(name).cloned()
    }

    /// Hala klien ini (dengan cookie sedia ada) ke aplikasi lain — cth. selepas restart.
    pub fn attach(&mut self, app: &TestApp) {
        self.router = app.router.clone();
    }

    pub async fn send(&mut self, method: Method, path: &str, body: Option<Value>) -> Resp {
        self.send_with(method, path, body, &[]).await
    }

    /// Seperti `send` tetapi dengan header tambahan (cth. `Origin`).
    pub async fn send_with(
        &mut self,
        method: Method,
        path: &str,
        body: Option<Value>,
        extra: &[(&str, &str)],
    ) -> Resp {
        let mut b = Request::builder().method(method).uri(path);
        for (k, v) in extra {
            b = b.header(*k, *v);
        }
        if !self.cookies.is_empty() {
            let c = self
                .cookies
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("; ");
            b = b.header(header::COOKIE, c);
        }
        let req = match body {
            Some(v) => b
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(v.to_string()))
                .unwrap(),
            None => b.body(Body::empty()).unwrap(),
        };
        let mut req = req;
        req.extensions_mut().insert(ConnectInfo(self.addr));

        let resp = self.router.clone().oneshot(req).await.unwrap();
        let (parts, body) = resp.into_parts();

        for v in parts.headers.get_all(header::SET_COOKIE) {
            let s = v.to_str().unwrap();
            let first = s.split(';').next().unwrap();
            if let Some((k, val)) = first.split_once('=') {
                if val.is_empty() {
                    self.cookies.remove(k);
                } else {
                    self.cookies.insert(k.into(), val.into());
                }
            }
        }

        let bytes = body.collect().await.unwrap().to_bytes();
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let json = serde_json::from_str(&text).unwrap_or(Value::Null);
        Resp {
            status: parts.status,
            headers: parts.headers,
            json,
            text,
        }
    }

    pub async fn get(&mut self, path: &str) -> Resp {
        self.send(Method::GET, path, None).await
    }
    pub async fn post(&mut self, path: &str, body: Value) -> Resp {
        self.send(Method::POST, path, Some(body)).await
    }
    pub async fn patch(&mut self, path: &str, body: Value) -> Resp {
        self.send(Method::PATCH, path, Some(body)).await
    }

    /// POST multipart dengan satu medan teks (`field`) dan satu medan fail (`file`).
    /// Dipakai oleh route registry `/api/registry/:kod/upload` yang perlukan kedua-dua bahagian itu.
    pub async fn post_multipart_file_field(
        &mut self,
        path: &str,
        field_name: &str,
        filename: &str,
        bytes: &[u8],
    ) -> Resp {
        let boundary = format!("----SamaraTest{}", Uuid::new_v4().simple());
        let mut body = Vec::new();
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"field\"\r\n\r\n{field_name}\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes(),
        );
        body.extend_from_slice(bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

        let mut b = Request::builder().method(Method::POST).uri(path);
        if !self.cookies.is_empty() {
            let c = self
                .cookies
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("; ");
            b = b.header(header::COOKIE, c);
        }
        let req = b
            .header(
                header::CONTENT_TYPE,
                format!("multipart/form-data; boundary={boundary}"),
            )
            .body(Body::from(body))
            .unwrap();
        let mut req = req;
        req.extensions_mut().insert(ConnectInfo(self.addr));

        let resp = self.router.clone().oneshot(req).await.unwrap();
        let (parts, body) = resp.into_parts();
        for v in parts.headers.get_all(header::SET_COOKIE) {
            let s = v.to_str().unwrap();
            let first = s.split(';').next().unwrap();
            if let Some((k, val)) = first.split_once('=') {
                if val.is_empty() {
                    self.cookies.remove(k);
                } else {
                    self.cookies.insert(k.into(), val.into());
                }
            }
        }
        let bytes = body.collect().await.unwrap().to_bytes();
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let json = serde_json::from_str(&text).unwrap_or(Value::Null);
        Resp {
            status: parts.status,
            headers: parts.headers,
            json,
            text,
        }
    }

    /// Daftar dengan CAPTCHA yang diselesaikan secara automatik.
    pub async fn register(&mut self, mut body: Value) -> Resp {
        let (token, answer) = self.captcha().await;
        body["captcha_token"] = json!(token);
        body["captcha_answer"] = json!(answer);
        self.post("/api/auth/register", body).await
    }

    /// Ambil cabaran CAPTCHA dan selesaikan (soalan "a + b" / "a − b").
    pub async fn captcha(&mut self) -> (String, u32) {
        let r = self.get("/api/auth/captcha").await;
        let token = r.json["token"].as_str().expect("token").to_string();
        let q = r.json["question"].as_str().expect("question");
        let nums: Vec<u32> = q
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|s| s.parse().ok())
            .collect();
        assert!(
            nums.len() >= 2,
            "CAPTCHA soalan dijangka 2 nombor, dapat {:?}: {q}",
            nums
        );
        let answer = if q.contains('−') || q.contains('-') {
            nums[0].saturating_sub(nums[1])
        } else {
            nums[0] + nums[1]
        };
        (token, answer)
    }

    /// Log masuk dengan CAPTCHA yang betul.
    pub async fn login(&mut self, emel: &str, pw: &str) -> Resp {
        let (token, answer) = self.captcha().await;
        self.post(
            "/api/auth/login",
            json!({
                "emel": emel, "kata_laluan": pw,
                "captcha_token": token, "captcha_answer": answer,
            }),
        )
        .await
    }
}

/// Ekstrak kata laluan sementara daripada badan emel (HTML, `&` di-escape).
pub fn extract_password(mail: &MailJob) -> String {
    let marker = "font-weight:700\">";
    let start = mail
        .body_html
        .find(marker)
        .expect("penanda kata laluan dalam emel")
        + marker.len();
    let end = mail.body_html[start..].find('<').expect("penutup") + start;
    mail.body_html[start..end]
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}
