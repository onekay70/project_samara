//! Ujian peranan & kebenaran sebagai DATA (jadual `roles`), bukan enum.
//! Ini jaminan bahawa aplikasi yang menggunakan enjin boleh menambah peranan sendiri.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;

async fn add_role(db: &PgPool, kod: &str, tahap: i32, kebenaran: &[&str]) {
    let k: Vec<String> = kebenaran.iter().map(|s| s.to_string()).collect();
    sqlx::query("INSERT INTO roles (kod, label, tahap, kebenaran) VALUES ($1, $2, $3, $4)")
        .bind(kod)
        .bind(format!("Peranan {kod}"))
        .bind(tahap)
        .bind(&k)
        .execute(db)
        .await
        .unwrap();
}

#[sqlx::test]
async fn core_roles_are_seeded_with_permissions(db: PgPool) {
    let rows: Vec<(String, bool, Vec<String>)> =
        sqlx::query_as("SELECT kod, is_system, kebenaran FROM roles ORDER BY tahap DESC")
            .fetch_all(&db)
            .await
            .unwrap();
    assert_eq!(rows[0], ("SUPER_ADMIN".into(), true, vec!["*".into()]));
    assert_eq!(rows[1].0, "PEGAWAI");
    assert!(rows[1].1);
    // Selepas 00019: PEGAWAI tiada kebenaran enjin admin (domain diberi migrasi app).
    assert!(
        rows[1].2.is_empty(),
        "PEGAWAI enjin patut kosong, dapat {:?}",
        rows[1].2
    );
    assert_eq!(rows[2], ("PENGGUNA_LUARAN".into(), true, vec![]));
}

#[sqlx::test]
async fn custom_role_with_admin_permission_gets_admin_but_not_super(db: PgPool) {
    add_role(&db, "AUDITOR", 60, &["admin.akses"]).await;
    add_role(&db, "TAMU", 5, &[]).await;
    let app = TestApp::new(db);
    let mut auditor = app.logged_in("auditor@ujian.test", "AUDITOR").await;
    let mut tamu = app.logged_in("tamu@ujian.test", "TAMU").await;

    assert_eq!(
        auditor.get("/api/admin/pengguna").await.status,
        StatusCode::OK
    );
    assert_eq!(
        auditor.get("/api/admin/lookup/negeri").await.status,
        StatusCode::FORBIDDEN,
        "bukan super"
    );
    assert_eq!(
        tamu.get("/api/admin/pengguna").await.status,
        StatusCode::FORBIDDEN
    );

    // Login mengarah ikut kebenaran admin
    let mut c = app.client();
    let r = c.login("auditor@ujian.test", STRONG_PW).await;
    assert_eq!(r.json["redirect"], "/admin/dashboard");
    assert_eq!(r.json["role"], "AUDITOR");
    let mut c = app.client();
    assert_eq!(
        c.login("tamu@ujian.test", STRONG_PW).await.json["redirect"],
        "/portal/dashboard"
    );
}

#[sqlx::test]
async fn permission_changes_apply_immediately(db: PgPool) {
    add_role(&db, "AUDITOR", 60, &["admin.akses"]).await;
    let app = TestApp::new(db);
    let mut c = app.logged_in("auditor@ujian.test", "AUDITOR").await;
    assert_eq!(c.get("/api/admin/pengguna").await.status, StatusCode::OK);

    sqlx::query("UPDATE roles SET kebenaran = '{}' WHERE kod = 'AUDITOR'")
        .execute(&app.db)
        .await
        .unwrap();
    assert_eq!(
        c.get("/api/admin/pengguna").await.status,
        StatusCode::FORBIDDEN
    );

    sqlx::query("UPDATE roles SET kebenaran = ARRAY['*'] WHERE kod = 'AUDITOR'")
        .execute(&app.db)
        .await
        .unwrap();
    assert_eq!(
        c.get("/api/admin/lookup/negeri").await.status,
        StatusCode::OK,
        "'*' = super"
    );
}

#[sqlx::test]
async fn me_reports_primary_role_by_level_and_permissions(db: PgPool) {
    add_role(&db, "KETUA", 70, &["modul.lulus"]).await;
    let app = TestApp::new(db);
    let id = app
        .make_user("dua@ujian.test", STRONG_PW, "PEGAWAI", false)
        .await;
    sqlx::query("INSERT INTO user_roles (user_id, role_kod) VALUES ($1, 'KETUA')")
        .bind(id)
        .execute(&app.db)
        .await
        .unwrap();

    let mut c = app.client();
    c.login("dua@ujian.test", STRONG_PW).await;
    let me = c.get("/api/auth/me").await;
    assert_eq!(
        me.json["role"], "KETUA",
        "tahap tertinggi menjadi peranan utama"
    );
    assert_eq!(me.json["roles"], json!(["KETUA", "PEGAWAI"]));
    let mut perms: Vec<String> = serde_json::from_value(me.json["permissions"].clone()).unwrap();
    perms.sort();
    // PEGAWAI (kosong di enjin) + KETUA (modul.lulus)
    assert_eq!(perms, vec!["modul.lulus"]);
}

#[sqlx::test]
async fn admin_assigns_custom_roles_and_rejects_unknown(db: PgPool) {
    add_role(&db, "AUDITOR", 60, &["admin.akses"]).await;
    let app = TestApp::new(db);
    let mut sa = app.logged_in("super@ujian.test", "SUPER_ADMIN").await;

    let ok = sa
        .post(
            "/api/admin/pengguna",
            json!({
                "nama_penuh": "Pengguna Auditor", "emel": "baru@ujian.test",
                "kata_laluan": "Sementara#123", "roles": ["AUDITOR", "AUDITOR"],
            }),
        )
        .await;
    assert_eq!(ok.status, StatusCode::CREATED, "{}", ok.json);
    assert_eq!(ok.json["pengguna"]["role"], "AUDITOR");
    assert_eq!(
        ok.json["pengguna"]["roles"],
        json!(["AUDITOR"]),
        "pendua dibuang"
    );

    for (nama, roles) in [
        ("tak wujud", json!(["XYZ"])),
        ("kosong", json!([])),
        ("huruf kecil", json!(["auditor"])),
    ] {
        let r = sa.post("/api/admin/pengguna", json!({
            "nama_penuh": "Pengguna X", "emel": format!("{}@ujian.test", nama.replace(' ', "")),
            "kata_laluan": "Sementara#123", "roles": roles,
        })).await;
        assert_eq!(
            r.status,
            StatusCode::BAD_REQUEST,
            "kes '{nama}': {}",
            r.json
        );
    }

    // Roles API menyenaraikan peranan baharu dengan kebenarannya
    let l = sa.get("/api/admin/roles").await;
    let a = l
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kod"] == "AUDITOR")
        .unwrap();
    assert_eq!(a["kebenaran"], json!(["admin.akses"]));
    assert_eq!(a["is_system"], false);
}

#[sqlx::test]
async fn super_admin_cannot_strip_own_super_permission(db: PgPool) {
    add_role(&db, "AUDITOR", 60, &["admin.akses"]).await;
    let app = TestApp::new(db);
    let id = app
        .make_user("super@ujian.test", STRONG_PW, "SUPER_ADMIN", false)
        .await;
    let mut sa = app.client();
    sa.login("super@ujian.test", STRONG_PW).await;

    let r = sa
        .patch(
            &format!("/api/admin/pengguna/{id}"),
            json!({
                "nama_penuh": "Pentadbir", "roles": ["AUDITOR"],
            }),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.json);

    // Peranan custom yang turut memberi '*' dibenarkan
    add_role(&app.db, "PENGURUS", 90, &["*"]).await;
    let r = sa
        .patch(
            &format!("/api/admin/pengguna/{id}"),
            json!({
                "nama_penuh": "Pentadbir", "roles": ["PENGURUS"],
            }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
}

#[sqlx::test]
async fn role_in_use_cannot_be_deleted_but_unused_can(db: PgPool) {
    add_role(&db, "AUDITOR", 60, &[]).await;
    add_role(&db, "KOSONG", 1, &[]).await;
    let app = TestApp::new(db);
    app.make_user("a@ujian.test", STRONG_PW, "AUDITOR", false)
        .await;

    let err = sqlx::query("DELETE FROM roles WHERE kod = 'AUDITOR'")
        .execute(&app.db)
        .await;
    assert!(err.is_err(), "peranan yang digunakan tidak boleh dipadam");
    sqlx::query("DELETE FROM roles WHERE kod = 'KOSONG'")
        .execute(&app.db)
        .await
        .unwrap();

    // Peranan dengan kod tidak sah ditolak oleh DB
    let bad = sqlx::query("INSERT INTO roles (kod, label) VALUES ('huruf kecil', 'x')")
        .execute(&app.db)
        .await;
    assert!(bad.is_err());
}

#[sqlx::test]
async fn registration_uses_default_role_and_can_be_closed(db: PgPool) {
    add_role(&db, "AHLI", 20, &[]).await;
    let app = TestApp::new(db);
    let mut c = app.client();

    // Tukar peranan lalai kepada AHLI
    sqlx::query("UPDATE roles SET is_default = FALSE WHERE is_default")
        .execute(&app.db)
        .await
        .unwrap();
    sqlx::query("UPDATE roles SET is_default = TRUE WHERE kod = 'AHLI'")
        .execute(&app.db)
        .await
        .unwrap();
    let r = c.register(json!({"nama_penuh": "Ahmad Ujian", "emel": "ahli@ujian.test", "no_kp": "900101145566"})).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);
    assert_eq!(r.json["pengguna"]["role"], "AHLI");

    // Hanya satu peranan lalai dibenarkan
    let two = sqlx::query("UPDATE roles SET is_default = TRUE WHERE kod = 'PENGGUNA_LUARAN'")
        .execute(&app.db)
        .await;
    assert!(two.is_err());

    // Tiada peranan lalai → pendaftaran awam ditutup, dan tiada pengguna dicipta
    sqlx::query("UPDATE roles SET is_default = FALSE")
        .execute(&app.db)
        .await
        .unwrap();
    let r = c
        .register(
            json!({"nama_penuh": "Ahmad Dua", "emel": "dua@ujian.test", "no_kp": "800202021234"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert!(r.ralat().contains("tidak dibuka"), "{}", r.ralat());
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users WHERE emel = 'dua@ujian.test'")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[sqlx::test]
async fn menus_follow_custom_roles(db: PgPool) {
    add_role(&db, "AUDITOR", 60, &["admin.akses"]).await;
    let app = TestApp::new(db);
    let mut sa = app.logged_in("super@ujian.test", "SUPER_ADMIN").await;

    // Menu untuk peranan tak wujud ditolak
    let bad = sa
        .post(
            "/api/admin/menus",
            json!({
                "title": "Laporan", "url": "/admin/laporan", "role_permissions": ["XYZ"],
            }),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{}", bad.json);

    let ok = sa
        .post(
            "/api/admin/menus",
            json!({
                "title": "Laporan Audit", "url": "/admin/laporan", "role_permissions": ["AUDITOR"],
            }),
        )
        .await;
    assert_eq!(ok.status, StatusCode::CREATED, "{}", ok.json);

    let mut auditor = app.logged_in("auditor@ujian.test", "AUDITOR").await;
    let m = auditor.get("/api/menus/me").await;
    assert_eq!(m.status, StatusCode::OK, "{}", m.json);
    let titles: Vec<&str> = m.json["tree"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, vec!["Laporan Audit"]);
    assert_eq!(m.json["menus"][0]["kod"], "AUDITOR");
    assert_eq!(m.json["menus"][0]["label"], "Peranan AUDITOR");

    // Peranan aktif mesti milik pengguna sendiri
    let x = auditor.get("/api/menus/me?active_role=SUPER_ADMIN").await;
    assert_eq!(x.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn roles_list_for_ui_hides_permissions_and_requires_login(db: PgPool) {
    add_role(&db, "AUDITOR", 60, &["admin.akses"]).await;
    let app = TestApp::new(db);
    assert_eq!(
        app.client().get("/api/roles").await.status,
        StatusCode::UNAUTHORIZED
    );

    let mut c = app.logged_in("luaran@ujian.test", "PENGGUNA_LUARAN").await;
    let r = c.get("/api/roles").await;
    assert_eq!(r.status, StatusCode::OK);
    let list = r.json.as_array().unwrap();
    assert!(list
        .iter()
        .any(|x| x["kod"] == "AUDITOR" && x["label"] == "Peranan AUDITOR" && x["tahap"] == 60));
    assert!(
        list.iter().all(|x| x.get("kebenaran").is_none()),
        "kebenaran tidak didedahkan"
    );
    assert!(list
        .iter()
        .any(|x| x["kod"] == "SUPER_ADMIN" && x["is_super"] == true));
    assert!(list
        .iter()
        .any(|x| x["kod"] == "PEGAWAI" && x["is_super"] == false));
}
