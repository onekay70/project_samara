//! Ujian integrasi pendaftaran awam (termasuk alamat berperingkat) dan profil.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{json, Value};
use sqlx::PgPool;

fn payload(emel: &str, no_kp: &str) -> Value {
    json!({ "nama_penuh": "Ahmad Ujian", "emel": emel, "no_kp": no_kp })
}

fn with(mut base: Value, extra: Value) -> Value {
    for (k, v) in extra.as_object().unwrap() {
        base[k] = v.clone();
    }
    base
}

fn full_address() -> Value {
    json!({
        "alamat": "No 1 Jalan Ujian",
        // Data rujukan PROMIS: Selangor > Klang > 41000
        "negeri_kod": "SGR", "bandar_kod": "1016", "poskod": "41000",
    })
}

// ---------------------------------------------------------------------
//  Aliran penuh: daftar → emel → log masuk pertama → tukar → profil
// ---------------------------------------------------------------------
#[sqlx::test]
async fn full_registration_flow(db: PgPool) {
    let mut app = TestApp::new(db);
    let mut c = app.client();

    let r = c
        .register(with(
            payload("Baru@Ujian.Test", "900101-14-5566"),
            full_address(),
        ))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);
    assert_eq!(
        r.json["pengguna"]["emel"], "baru@ujian.test",
        "emel dinormalkan huruf kecil"
    );
    assert_eq!(
        r.json["pengguna"]["no_kp"], "900101145566",
        "No. KP dinormalkan tanpa sengkang"
    );
    assert_eq!(r.json["pengguna"]["role"], "PENGGUNA_LUARAN");
    assert_eq!(r.json["pengguna"]["require_password_change"], true);
    assert!(
        r.json.get("kata_laluan").is_none() && !r.text.contains("kata_laluan_hash"),
        "respons tidak boleh mendedahkan kata laluan/hash"
    );

    // Alamat tersimpan dalam DB
    let (alamat, negeri, poskod): (Option<String>, Option<String>, Option<String>) =
        sqlx::query_as(
            "SELECT alamat, negeri_kod, poskod_kod FROM users WHERE emel = 'baru@ujian.test'",
        )
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(alamat.as_deref(), Some("No 1 Jalan Ujian"));
    assert_eq!(negeri.as_deref(), Some("SGR"));
    assert_eq!(poskod.as_deref(), Some("1016-41000"));

    // Roles dalam user_roles
    let (n,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM user_roles ur JOIN users u ON u.id = ur.user_id
         WHERE u.emel = 'baru@ujian.test' AND ur.role_kod = 'PENGGUNA_LUARAN'",
    )
    .fetch_one(&app.db)
    .await
    .unwrap();
    assert_eq!(n, 1);

    // Emel kata laluan sementara: sensitif, ditujukan kepada pendaftar
    let mail = app.take_mail().expect("emel selamat datang");
    assert_eq!(mail.recipient, "baru@ujian.test");
    assert!(mail.sensitive);
    let temp = extract_password(&mail);
    assert!(temp.len() >= 12);

    // Kata laluan sementara berfungsi tetapi wajib ditukar
    let r = c.login("baru@ujian.test", &temp).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    assert_eq!(r.json["must_change_password"], true);
    assert_eq!(r.json["redirect"], "/kemaskini-kata-laluan");

    let r = c
        .post(
            "/api/auth/change-password",
            json!({
        "kata_laluan_lama": temp, "kata_laluan_baharu": STRONG_PW }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);

    // Profil memulangkan alamat yang didaftarkan
    let p = c.get("/api/auth/profile").await;
    assert_eq!(p.status, StatusCode::OK);
    assert_eq!(p.json["negeri_kod"], "SGR");
    assert_eq!(p.json["bandar_kod"], "1016");
    assert_eq!(p.json["poskod_kod"], "1016-41000");
    assert_eq!(
        p.json["poskod"], "41000",
        "profil memulangkan poskod untuk medan teks"
    );
    assert_eq!(p.json["alamat"], "No 1 Jalan Ujian");
}

#[sqlx::test]
async fn registration_without_address_is_allowed(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    let r = c
        .register(payload("tanpa@ujian.test", "900101145566"))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);
    let (negeri,): (Option<String>,) =
        sqlx::query_as("SELECT negeri_kod FROM users WHERE emel = 'tanpa@ujian.test'")
            .fetch_one(&app.db)
            .await
            .unwrap();
    assert!(negeri.is_none());
}

// ---------------------------------------------------------------------
//  Pengesahan input
// ---------------------------------------------------------------------
#[sqlx::test]
async fn duplicate_email_or_no_kp_rejected(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    assert_eq!(
        c.register(payload("satu@ujian.test", "900101145566"))
            .await
            .status,
        StatusCode::CREATED
    );

    // Emel sama (huruf besar pun dikesan)
    let r = c.register(payload("SATU@ujian.test", "800202021234")).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    // No. KP sama, format berbeza
    let r = c
        .register(payload("dua@ujian.test", "900101-14-5566"))
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    // Mesej yang sama untuk kedua-duanya (tidak menunjukkan medan mana yang wujud)
    assert_eq!(r.ralat(), "Emel atau No. KP telah didaftarkan.");

    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users WHERE emel LIKE '%@ujian.test'")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(n, 1);
}

#[sqlx::test]
async fn invalid_fields_rejected(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();

    let cases = [
        (
            "nama pendek",
            json!({"nama_penuh": "Ab", "emel": "a@b.c", "no_kp": "900101145566"}),
        ),
        (
            "emel tak sah",
            json!({"nama_penuh": "Ahmad", "emel": "bukan-emel", "no_kp": "900101145566"}),
        ),
        (
            "no_kp pendek",
            json!({"nama_penuh": "Ahmad", "emel": "a@b.c", "no_kp": "12345"}),
        ),
        (
            "no_kp huruf",
            json!({"nama_penuh": "Ahmad", "emel": "a@b.c", "no_kp": "90010114556A"}),
        ),
    ];
    for (name, body) in cases {
        let r = c.register(body).await;
        assert_eq!(
            r.status,
            StatusCode::BAD_REQUEST,
            "kes '{name}': {}",
            r.json
        );
    }
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(n, 0, "tiada pengguna patut dicipta daripada input tak sah");
}

#[sqlx::test]
async fn address_hierarchy_is_validated(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    let base = payload("alamat@ujian.test", "900101145566");

    let bad = [
        ("bandar tanpa negeri", json!({"bandar_kod": "1016"})),
        (
            "bandar negeri lain",
            json!({"negeri_kod": "KDH", "bandar_kod": "1016"}),
        ),
        ("negeri tak wujud", json!({"negeri_kod": "XXX"})),
        (
            "poskod langkau",
            json!({"negeri_kod": "SGR", "poskod": "41000"}),
        ),
        (
            "poskod terlalu pendek",
            json!({"negeri_kod": "SGR", "bandar_kod": "1016", "poskod": "4100"}),
        ),
        (
            "poskod bukan digit",
            json!({"negeri_kod": "SGR", "bandar_kod": "1016", "poskod": "41a00"}),
        ),
        (
            "poskod terlalu panjang",
            json!({"negeri_kod": "SGR", "bandar_kod": "1016", "poskod": "410000"}),
        ),
        ("alamat terlalu panjang", json!({"alamat": "x".repeat(301)})),
    ];
    for (name, extra) in bad {
        let r = c.register(with(base.clone(), extra)).await;
        assert_eq!(
            r.status,
            StatusCode::BAD_REQUEST,
            "kes '{name}': {}",
            r.json
        );
    }

    // Separa (hanya negeri + bandar) dibenarkan
    let ok = c
        .register(with(
            base.clone(),
            json!({"negeri_kod": "SGR", "bandar_kod": "1016"}),
        ))
        .await;
    assert_eq!(ok.status, StatusCode::CREATED, "{}", ok.json);
}

#[sqlx::test]
async fn inactive_reference_codes_rejected(db: PgPool) {
    let app = TestApp::new(db);
    sqlx::query("UPDATE ref_bandar SET is_active = FALSE WHERE kod = '1016'")
        .execute(&app.db)
        .await
        .unwrap();
    let mut c = app.client();
    let r = c
        .register(with(
            payload("nonaktif@ujian.test", "900101145566"),
            json!({"negeri_kod": "SGR", "bandar_kod": "1016"}),
        ))
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);

    // Dan tidak muncul dalam lookup awam
    let l = c.get("/api/lookup/bandar/SGR").await;
    let kods: Vec<&str> = l
        .json
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["kod"].as_str().unwrap())
        .collect();
    assert!(!kods.contains(&"1016") && kods.contains(&"1001"));
}

#[sqlx::test]
async fn html_in_name_is_escaped_in_email(db: PgPool) {
    let mut app = TestApp::new(db);
    let mut c = app.client();
    let r = c.register(json!({
        "nama_penuh": "<script>alert(1)</script>", "emel": "xss@ujian.test", "no_kp": "900101145566",
    })).await;
    assert_eq!(r.status, StatusCode::CREATED);
    let mail = app.take_mail().unwrap();
    assert!(
        !mail.body_html.contains("<script>"),
        "nama mesti di-escape dalam badan emel"
    );
    assert!(mail.body_html.contains("&lt;script&gt;"));
}

#[sqlx::test]
async fn registration_is_rate_limited(db: PgPool) {
    let app = TestApp::with_limits(db, Limits::production());
    let mut c = app.client();
    let mut last = StatusCode::OK;
    for i in 0..6 {
        let r = c
            .register(json!({"nama_penuh": "x", "emel": "x", "no_kp": "1"}))
            .await;
        if i < 5 {
            assert_eq!(r.status, StatusCode::BAD_REQUEST);
        }
        last = r.status;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test]
async fn oversized_body_rejected(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    // Route auth ada had body sendiri 64 KB (AUTH_MAX_BODY_BYTES), lebih
    // ketat daripada had global 6 MiB untuk upload registry. Body mesti
    // lebih besar daripada had auth itu untuk ditolak 413.
    // Alamat 301 aksara sudah ditolak 400 oleh semakan medan (lihat
    // address_hierarchy_is_validated), jadi uji lapisan body-limit di sini.
    let r = c
        .register(with(
            payload("besar@ujian.test", "900101145566"),
            json!({"alamat": "x".repeat(samara_core::app::AUTH_MAX_BODY_BYTES + 1)}),
        ))
        .await;
    assert_eq!(r.status, StatusCode::PAYLOAD_TOO_LARGE);
}

// ---------------------------------------------------------------------
//  Kemaskini profil
// ---------------------------------------------------------------------
#[sqlx::test]
async fn profile_update_persists_and_validates_address(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.logged_in("profil@ujian.test", "PENGGUNA_LUARAN").await;

    let ok = c
        .patch(
            "/api/auth/profile",
            json!({
                "nama_penuh": "Nama Baharu", "no_telefon": "012-3456789",
                "no_kp": "900101-14-5566", "jabatan": "Unit A",
                "alamat": "Jalan 2", "negeri_kod": "SGR", "bandar_kod": "1001",
            }),
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK, "{}", ok.json);

    let p = c.get("/api/auth/profile").await;
    assert_eq!(p.json["nama_penuh"], "Nama Baharu");
    assert_eq!(p.json["no_kp"], "900101145566");
    assert_eq!(p.json["bandar_kod"], "1001");

    // Alamat tidak sah → ditolak dan data lama kekal
    let bad = c
        .patch(
            "/api/auth/profile",
            json!({
                "nama_penuh": "Nama Lain", "negeri_kod": "KDH", "bandar_kod": "1001",
            }),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    let p = c.get("/api/auth/profile").await;
    assert_eq!(p.json["nama_penuh"], "Nama Baharu");

    // Kosongkan alamat (null) dibenarkan
    let clear = c
        .patch(
            "/api/auth/profile",
            json!({
                "nama_penuh": "Nama Baharu", "alamat": null, "negeri_kod": null,
            }),
        )
        .await;
    assert_eq!(clear.status, StatusCode::OK);
    let p = c.get("/api/auth/profile").await;
    assert!(p.json["negeri_kod"].is_null() && p.json["bandar_kod"].is_null());
}

#[sqlx::test]
async fn profile_cannot_change_email_or_role(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.logged_in("kekal@ujian.test", "PENGGUNA_LUARAN").await;
    let r = c
        .patch(
            "/api/auth/profile",
            json!({
                "nama_penuh": "Penyerang", "emel": "lain@ujian.test", "role": "SUPER_ADMIN",
                "roles": ["SUPER_ADMIN"], "status": "AKTIF",
            }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);

    let me = c.get("/api/auth/me").await;
    assert_eq!(me.json["role"], "PENGGUNA_LUARAN");
    let (emel,): (String,) =
        sqlx::query_as("SELECT emel FROM users WHERE nama_penuh = 'Penyerang'")
            .fetch_one(&app.db)
            .await
            .unwrap();
    assert_eq!(emel, "kekal@ujian.test");
    // Dan tidak boleh akses API admin
    assert_eq!(
        c.get("/api/admin/pengguna").await.status,
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test]
async fn profile_requires_login(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    assert_eq!(
        c.get("/api/auth/profile").await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        c.patch("/api/auth/profile", json!({"nama_penuh": "Abc"}))
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
}

// ---------------------------------------------------------------------
//  CAPTCHA pada pendaftaran
// ---------------------------------------------------------------------
#[sqlx::test]
async fn registration_requires_valid_single_use_captcha(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    let body = payload("bot@ujian.test", "900101145566");

    // Tiada CAPTCHA
    let r = c.post("/api/auth/register", body.clone()).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert!(r.ralat().contains("CAPTCHA"), "{}", r.ralat());

    // Jawapan salah
    let (token, answer) = c.captcha().await;
    let r = c
        .post(
            "/api/auth/register",
            with(
                body.clone(),
                json!({"captcha_token": token, "captcha_answer": answer + 1}),
            ),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert!(r.ralat().contains("CAPTCHA"));

    // Token yang sama dengan jawapan betul pun tidak boleh digunakan semula
    let r = c
        .post(
            "/api/auth/register",
            with(
                body.clone(),
                json!({"captcha_token": token, "captcha_answer": answer}),
            ),
        )
        .await;
    assert!(r.ralat().contains("CAPTCHA"));

    // Tiada pengguna dicipta oleh percubaan di atas
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(n, 0);

    // Dengan CAPTCHA baharu yang betul → berjaya
    assert_eq!(c.register(body).await.status, StatusCode::CREATED);
}

#[sqlx::test]
async fn failed_captcha_on_register_is_audited(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    c.post(
        "/api/auth/register",
        payload("audit@ujian.test", "900101145566"),
    )
    .await;
    let (n,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM audit_trails WHERE action = 'REGISTER_FAILED'")
            .fetch_one(&app.db)
            .await
            .unwrap();
    assert_eq!(n, 1);
}

// ---------------------------------------------------------------------
//  Data rujukan PROMIS (migrasi 14) dan lookup awam
// ---------------------------------------------------------------------
#[sqlx::test]
async fn promis_reference_data_is_loaded(db: PgPool) {
    let app = TestApp::new(db);
    let count = |sql: &'static str| {
        let db = app.db.clone();
        async move {
            sqlx::query_as::<_, (i64,)>(sql)
                .fetch_one(&db)
                .await
                .unwrap()
                .0
        }
    };
    assert_eq!(count("SELECT COUNT(*) FROM ref_negeri").await, 18);
    assert!(count("SELECT COUNT(*) FROM ref_bandar").await > 500);
    assert!(count("SELECT COUNT(*) FROM ref_poskod").await > 2500);
    // Hierarki lama dikosongkan
    assert_eq!(count("SELECT COUNT(*) FROM ref_daerah").await, 0);
    assert_eq!(count("SELECT COUNT(*) FROM ref_mukim").await, 0);
    // Tiada poskod yatim (FK dikuatkuasakan) dan kod poskod = "{bandar}-{poskod}"
    assert_eq!(
        count("SELECT COUNT(*) FROM ref_poskod WHERE kod <> bandar_kod || '-' || poskod").await,
        0
    );
    // "Luar Negara" & "Tiada Maklumat" tidak aktif
    assert_eq!(
        count("SELECT COUNT(*) FROM ref_negeri WHERE kod IN ('LN','TM') AND is_active").await,
        0
    );
}

#[sqlx::test]
async fn public_lookup_serves_negeri_bandar_poskod(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();

    let n = c.get("/api/lookup/negeri").await;
    let kods: Vec<&str> = n
        .json
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["kod"].as_str().unwrap())
        .collect();
    assert!(kods.contains(&"SGR") && kods.contains(&"KUL"));
    assert!(
        !kods.contains(&"LN") && !kods.contains(&"TM"),
        "negeri tidak aktif disembunyikan"
    );

    let b = c.get("/api/lookup/bandar/SGR").await;
    assert!(b
        .json
        .as_array()
        .unwrap()
        .iter()
        .any(|x| x["kod"] == "1016" && x["nama"] == "KLANG"));

    let p = c.get("/api/lookup/poskod/1016").await;
    let rows = p.json.as_array().unwrap();
    assert!(rows
        .iter()
        .any(|x| x["kod"] == "1016-41000" && x["poskod"] == "41000"));
    assert!(rows.iter().all(|x| x["bandar_kod"] == "1016"));
}
// ---------------------------------------------------------------------
//  Poskod sebagai medan teks: cipta rekod di bawah bandar jika belum wujud
// ---------------------------------------------------------------------
async fn poskod_rows(db: &PgPool, kod: &str) -> Vec<(String, String, String, bool)> {
    sqlx::query_as("SELECT bandar_kod, poskod, sumber, is_active FROM ref_poskod WHERE kod = $1")
        .bind(kod)
        .fetch_all(db)
        .await
        .unwrap()
}

#[sqlx::test]
async fn unknown_poskod_is_created_under_chosen_bandar(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    assert!(poskod_rows(&app.db, "1016-99999").await.is_empty());

    let r = c
        .register(with(
            payload("baru@ujian.test", "900101145566"),
            json!({"negeri_kod": "SGR", "bandar_kod": "1016", "poskod": "99999"}),
        ))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);

    let rows = poskod_rows(&app.db, "1016-99999").await;
    assert_eq!(
        rows,
        vec![("1016".into(), "99999".into(), "PENGGUNA".into(), true)]
    );
    let (pk,): (Option<String>,) =
        sqlx::query_as("SELECT poskod_kod FROM users WHERE emel = 'baru@ujian.test'")
            .fetch_one(&app.db)
            .await
            .unwrap();
    assert_eq!(pk.as_deref(), Some("1016-99999"));

    // Kini muncul dalam cadangan lookup awam untuk bandar itu sahaja
    let l = c.get("/api/lookup/poskod/1016").await;
    assert!(l
        .json
        .as_array()
        .unwrap()
        .iter()
        .any(|x| x["poskod"] == "99999"));
    let other = c.get("/api/lookup/poskod/1001").await;
    assert!(!other
        .json
        .as_array()
        .unwrap()
        .iter()
        .any(|x| x["poskod"] == "99999"));
}

#[sqlx::test]
async fn existing_poskod_is_reused_not_duplicated(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    let (before,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM ref_poskod")
        .fetch_one(&app.db)
        .await
        .unwrap();

    let r = c
        .register(with(
            payload("a@ujian.test", "900101145566"),
            full_address(),
        ))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);
    // Dua pengguna dengan poskod baharu yang sama → satu rekod sahaja
    for (i, kp) in ["800202021234", "700303031234"].iter().enumerate() {
        let r = c
            .register(with(
                payload(&format!("n{i}@ujian.test"), kp),
                json!({"negeri_kod": "SGR", "bandar_kod": "1016", "poskod": "88888"}),
            ))
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);
    }

    let (after,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM ref_poskod")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(after, before + 1);
    assert_eq!(
        poskod_rows(&app.db, "1016-41000").await[0].2,
        "PROMIS",
        "rekod PROMIS tidak diubah"
    );
}

#[sqlx::test]
async fn deactivated_poskod_cannot_be_reentered(db: PgPool) {
    let app = TestApp::new(db);
    sqlx::query("UPDATE ref_poskod SET is_active = FALSE WHERE kod = '1016-41000'")
        .execute(&app.db)
        .await
        .unwrap();
    let mut c = app.client();
    let r = c
        .register(with(
            payload("x@ujian.test", "900101145566"),
            full_address(),
        ))
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.json);
    // Tidak diaktifkan semula secara senyap
    assert!(!poskod_rows(&app.db, "1016-41000").await[0].3);
}

#[sqlx::test]
async fn failed_registration_does_not_create_poskod(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    assert_eq!(
        c.register(payload("dup@ujian.test", "900101145566"))
            .await
            .status,
        StatusCode::CREATED
    );

    // Emel sudah wujud → ditolak sebelum sebarang poskod dicipta
    let r = c
        .register(with(
            payload("dup@ujian.test", "800202021234"),
            json!({"negeri_kod": "SGR", "bandar_kod": "1016", "poskod": "77777"}),
        ))
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert!(poskod_rows(&app.db, "1016-77777").await.is_empty());
}

#[sqlx::test]
async fn client_cannot_supply_poskod_kod_directly(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app.client();
    // poskod_kod milik bandar lain diabaikan; hanya medan `poskod` + bandar dipercayai
    let r = c.register(with(payload("inj@ujian.test", "900101145566"),
        json!({"negeri_kod": "SGR", "bandar_kod": "1016", "poskod": "41000", "poskod_kod": "1001-68000"}))).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);
    let (pk,): (Option<String>,) =
        sqlx::query_as("SELECT poskod_kod FROM users WHERE emel = 'inj@ujian.test'")
            .fetch_one(&app.db)
            .await
            .unwrap();
    assert_eq!(pk.as_deref(), Some("1016-41000"));
}

#[sqlx::test]
async fn profile_update_can_add_new_poskod_and_clear_it(db: PgPool) {
    let app = TestApp::new(db);
    let mut c = app
        .logged_in("poskodprofil@ujian.test", "PENGGUNA_LUARAN")
        .await;

    let ok = c.patch("/api/auth/profile", json!({
        "nama_penuh": "Nama Profil", "negeri_kod": "SGR", "bandar_kod": "1001", "poskod": "66666",
    })).await;
    assert_eq!(ok.status, StatusCode::OK, "{}", ok.json);
    assert_eq!(poskod_rows(&app.db, "1001-66666").await.len(), 1);
    let p = c.get("/api/auth/profile").await;
    assert_eq!(p.json["poskod"], "66666");
    assert_eq!(p.json["poskod_kod"], "1001-66666");

    // Poskod tanpa bandar ditolak, dan tiada rekod dicipta
    let bad = c
        .patch(
            "/api/auth/profile",
            json!({
                "nama_penuh": "Nama Profil", "negeri_kod": "SGR", "poskod": "55555",
            }),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    assert!(poskod_rows(&app.db, "SGR-55555").await.is_empty());

    // Kosongkan poskod
    let clear = c
        .patch(
            "/api/auth/profile",
            json!({
                "nama_penuh": "Nama Profil", "negeri_kod": "SGR", "bandar_kod": "1001",
            }),
        )
        .await;
    assert_eq!(clear.status, StatusCode::OK);
    let p = c.get("/api/auth/profile").await;
    assert!(p.json["poskod"].is_null() && p.json["poskod_kod"].is_null());
}
