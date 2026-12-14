//! Utiliti ujian produk: `build_app` + modul domain + klien HTTP.
#![allow(dead_code)]

use std::{collections::HashMap, net::SocketAddr, sync::Arc};

use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{header, Method, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use samara_core::{
    app::{build_app, AppConfig, DEFAULT_APP_NAME, DEFAULT_SESSION_COOKIE},
    handlers::auth::hash_password_async,
    middleware::rate_limit::RateLimiter,
    services::{
        modules::{self, ModuleFlags, ModuleSpec},
        MailJob, Mailer,
    },
    state::AppState,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use tokio::sync::{broadcast, mpsc};
use tower::ServiceExt;
use uuid::Uuid;

pub const STRONG_PW: &str = "Ujian#Kukuh2026!";

pub async fn run_app_migrations(db: &PgPool) {
    samara_core::run_app_migrations(db, &sqlx::migrate!("./migrations"))
        .await
        .expect("migrasi domain apps/samara");
}

pub async fn register_domain(db: &PgPool) -> ModuleFlags {
    modules::register(
        db,
        &[
            ModuleSpec {
                kod: samara::cari::KOD,
                nama: "Carian",
                keterangan: "ujian",
                sort_order: 190,
                menu_title: Some("Carian"),
                menu_url: Some("/cari"),
                menu_icon: Some("🔍"),
                menu_group: None,
                roles: &["PEGAWAI"],
            },
            ModuleSpec {
                kod: samara::inventori::KOD,
                nama: "Inventori",
                keterangan: "ujian",
                sort_order: 210,
                menu_title: Some("Inventori"),
                menu_url: Some("/inventori"),
                menu_icon: Some("📦"),
                menu_group: None,
                roles: &["PEGAWAI"],
            },
            ModuleSpec {
                kod: samara::peminjaman::KOD,
                nama: "Peminjaman",
                keterangan: "ujian",
                sort_order: 220,
                menu_title: Some("Peminjaman"),
                menu_url: Some("/peminjaman"),
                menu_icon: Some("🔄"),
                menu_group: None,
                roles: &["PEGAWAI", "PENGGUNA_LUARAN"],
            },
            ModuleSpec {
                kod: samara::laporan::KOD,
                nama: "Laporan",
                keterangan: "ujian",
                sort_order: 230,
                menu_title: Some("Laporan"),
                menu_url: Some("/laporan"),
                menu_icon: Some("📑"),
                menu_group: None,
                roles: &["PEGAWAI"],
            },
            ModuleSpec {
                kod: samara::aduan::KOD,
                nama: "Aduan",
                keterangan: "ujian",
                sort_order: 260,
                menu_title: Some("Aduan"),
                menu_url: Some("/aduan"),
                menu_icon: Some("📩"),
                menu_group: None,
                roles: &["PEGAWAI", "PENGGUNA_LUARAN"],
            },
            ModuleSpec {
                kod: samara::dokumen::KOD,
                nama: "Dokumen",
                keterangan: "ujian",
                sort_order: 270,
                menu_title: Some("Dokumen"),
                menu_url: Some("/dokumen"),
                menu_icon: Some("📁"),
                menu_group: None,
                roles: &["PEGAWAI", "PENGGUNA_LUARAN"],
            },
            ModuleSpec {
                kod: samara::integrasi::KOD,
                nama: "API Docs",
                keterangan: "ujian",
                sort_order: 290,
                menu_title: Some("API Docs"),
                menu_url: Some("/docs-api"),
                menu_icon: Some("📘"),
                menu_group: None,
                roles: &["SUPER_ADMIN"],
            },
        ],
    )
    .await
    .expect("register modul")
}

pub struct TestApp {
    pub router: Router,
    pub db: PgPool,
}

impl TestApp {
    pub fn new(db: PgPool, modules: ModuleFlags) -> Self {
        let (mail_tx, _mail_rx) = mpsc::channel::<MailJob>(8);
        let (notif_tx, _) = broadcast::channel(8);
        let secret = Arc::new(b"ujian-rahsia-captcha-1234567890".to_vec());
        let g = (10_000usize, 60u64);

        let state = AppState {
            db: db.clone(),
            login_limiter: Arc::new(RateLimiter::new(g.0, g.1)),
            daftar_limiter: Arc::new(RateLimiter::new(g.0, g.1)),
            forgot_limiter: Arc::new(RateLimiter::new(g.0, g.1)),
            forgot_email_limiter: Arc::new(RateLimiter::new(g.0, g.1)),
            change_pw_limiter: Arc::new(RateLimiter::new(g.0, g.1)),
            captcha_limiter: Arc::new(RateLimiter::new(g.0, g.1)),
            mailer: Mailer::from_sender(mail_tx),
            notif_tx,
            captcha_secret: secret,
            trust_proxy: false,
            app_name: DEFAULT_APP_NAME.into(),
            modules,
            oidc: None,
            mfa_enforce_roles: std::sync::Arc::new(Vec::new()),
            metrics: std::sync::Arc::new(samara_core::services::metrics::ProcessMetrics::default()),
            metrics_public: false,
            dual_control: false,
        };
        let cfg = AppConfig {
            secure: false,
            allowed_origin: "http://localhost".into(),
            app_name: DEFAULT_APP_NAME.into(),
            session_cookie: DEFAULT_SESSION_COOKIE.into(),
        };
        let extra = samara::cari::router()
            .merge(samara::inventori::router())
            .merge(samara::peminjaman::router())
            .merge(samara::portal::router())
            .merge(samara::laporan::router())
            .merge(samara::aduan::router())
            .merge(samara::dokumen::router())
            .merge(samara::integrasi::router());
        let router = build_app(state, &cfg, extra).expect("build_app");
        Self { router, db }
    }

    pub fn client(&self) -> Client {
        Client {
            router: self.router.clone(),
            cookies: HashMap::new(),
            addr: "10.0.0.1:50000".parse().unwrap(),
        }
    }

    pub async fn make_user(&self, emel: &str, role: &str) -> Uuid {
        let hash = hash_password_async(STRONG_PW.to_string()).await.unwrap();
        let (id,): (Uuid,) = sqlx::query_as(
            "INSERT INTO users (nama_penuh, emel, kata_laluan_hash, status, require_password_change)
             VALUES ($1, $2, $3, 'AKTIF', false) RETURNING id")
            .bind(format!("Pengguna {emel}")).bind(emel).bind(hash)
            .fetch_one(&self.db).await.unwrap();
        sqlx::query("INSERT INTO user_roles (user_id, role_kod) VALUES ($1, $2)")
            .bind(id)
            .bind(role)
            .execute(&self.db)
            .await
            .unwrap();
        id
    }

    pub async fn logged_in(&self, emel: &str, role: &str) -> Client {
        self.make_user(emel, role).await;
        let mut c = self.client();
        let r = c.login(emel, STRONG_PW).await;
        assert_eq!(r.status, StatusCode::OK, "log masuk gagal: {}", r.json);
        c
    }

    pub async fn set_jabatan(&self, emel: &str, jabatan: Option<&str>) {
        sqlx::query("UPDATE users SET jabatan = $2 WHERE emel = $1")
            .bind(emel)
            .bind(jabatan)
            .execute(&self.db)
            .await
            .unwrap();
    }
}

pub struct Resp {
    pub status: StatusCode,
    pub json: Value,
}

pub struct Client {
    router: Router,
    cookies: HashMap<String, String>,
    pub addr: SocketAddr,
}

impl Client {
    pub async fn send(&mut self, method: Method, path: &str, body: Option<Value>) -> Resp {
        self.send_headers(method, path, body, &[]).await
    }

    pub async fn send_headers(
        &mut self,
        method: Method,
        path: &str,
        body: Option<Value>,
        extra: &[(&str, &str)],
    ) -> Resp {
        let mut b = Request::builder().method(method).uri(path);
        if !self.cookies.is_empty() {
            let c = self
                .cookies
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("; ");
            b = b.header(header::COOKIE, c);
        }
        for (k, v) in extra {
            b = b.header(*k, *v);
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
            json,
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
    pub async fn delete(&mut self, path: &str) -> Resp {
        self.send(Method::DELETE, path, None).await
    }

    /// POST multipart (satu medan `file`).
    pub async fn post_multipart_file(&mut self, path: &str, filename: &str, bytes: &[u8]) -> Resp {
        let boundary = format!("----SamaraTest{}", uuid::Uuid::new_v4().simple());
        let mut body = Vec::new();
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
            json,
        }
    }

    pub async fn get_api_key(&mut self, path: &str, key: &str) -> Resp {
        self.send_headers(Method::GET, path, None, &[("x-api-key", key)])
            .await
    }
    pub async fn post_api_key(&mut self, path: &str, key: &str, body: Value) -> Resp {
        self.send_headers(Method::POST, path, Some(body), &[("x-api-key", key)])
            .await
    }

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
