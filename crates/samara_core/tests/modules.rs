//! Ujian pengurusan modul: daftar, gate, enable/disable.

mod common;

use axum::http::StatusCode;
use axum::{extract::State, routing::get, Json, Router};
use common::*;
use samara_core::{
    error::AppError,
    services::modules::{self, ModuleSpec},
    state::AppState,
};
use serde_json::json;
use sqlx::PgPool;

const KOD: &str = "ujian_modul";

fn modul_router() -> Router<AppState> {
    async fn ok(State(s): State<AppState>) -> Result<Json<serde_json::Value>, AppError> {
        modules::ensure_enabled(&s, KOD).await?;
        Ok(Json(json!({"ok": true})))
    }
    Router::new().route("/api/ujian-modul", get(ok))
}

fn spec() -> ModuleSpec {
    ModuleSpec {
        kod: KOD,
        nama: "Ujian",
        keterangan: "Modul ujian",
        sort_order: 99,
        menu_title: Some("Ujian Modul"),
        menu_url: Some("/api/ujian-modul"),
        menu_icon: Some("🧪"),
        menu_group: None,
        roles: &["SUPER_ADMIN"],
    }
}

#[sqlx::test]
async fn register_creates_row_and_menu(db: PgPool) {
    let flags = modules::register(&db, &[spec()]).await.unwrap();
    assert!(flags.is_enabled(KOD));

    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM app_modules WHERE kod = $1")
        .bind(KOD)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(n, 1);

    let (active,): (bool,) =
        sqlx::query_as("SELECT is_active FROM sys_menus WHERE url = '/api/ujian-modul'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert!(active);
}

#[sqlx::test]
async fn disable_blocks_route_and_hides_menu(db: PgPool) {
    let flags = modules::register(&db, &[spec()]).await.unwrap();
    let app = TestApp::with_extra(
        db,
        Limits::generous(),
        modul_router(),
        flags,
        Vec::new(),
        false,
    );
    let mut c = app.logged_in("mod@ujian.test", "SUPER_ADMIN").await;

    assert_eq!(c.get("/api/ujian-modul").await.status, StatusCode::OK);

    let r = c
        .patch(
            "/api/admin/modules/ujian_modul",
            json!({"is_enabled": false}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    assert_eq!(
        c.get("/api/ujian-modul").await.status,
        StatusCode::NOT_FOUND
    );

    let (active,): (bool,) =
        sqlx::query_as("SELECT is_active FROM sys_menus WHERE url = '/api/ujian-modul'")
            .fetch_one(&app.db)
            .await
            .unwrap();
    assert!(!active);

    assert_eq!(
        c.patch(
            "/api/admin/modules/ujian_modul",
            json!({"is_enabled": true})
        )
        .await
        .status,
        StatusCode::OK
    );
    assert_eq!(c.get("/api/ujian-modul").await.status, StatusCode::OK);
}

#[sqlx::test]
async fn modules_admin_requires_super_admin(db: PgPool) {
    let flags = modules::register(&db, &[spec()]).await.unwrap();
    let app = TestApp::with_extra(
        db,
        Limits::generous(),
        modul_router(),
        flags,
        Vec::new(),
        false,
    );

    let mut pegawai = app.logged_in("peg@ujian.test", "PEGAWAI").await;
    assert_eq!(
        pegawai.get("/api/admin/modules").await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        pegawai
            .patch(
                "/api/admin/modules/ujian_modul",
                json!({"is_enabled": false})
            )
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    let mut admin = app.logged_in("sa@ujian.test", "SUPER_ADMIN").await;
    assert_eq!(admin.get("/api/admin/modules").await.status, StatusCode::OK);
}
