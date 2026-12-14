//! Ujian integrasi modul domain Inventori + Peminjaman + Laporan + Carian.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;

async fn boot(db: PgPool) -> TestApp {
    run_app_migrations(&db).await;
    let flags = register_domain(&db).await;
    TestApp::new(db, flags)
}

#[sqlx::test(migrations = "../../crates/samara_core/migrations")]
async fn inventori_crud_and_search(db: PgPool) {
    let app = boot(db).await;
    let mut c = app.logged_in("inv@ujian.test", "SUPER_ADMIN").await;

    let r = c
        .post(
            "/api/inventori/aset",
            json!({
                "kod": "AST-U01",
                "nama": "Laptop Ujian",
                "kategori": "IT",
                "lokasi": "Bilik A",
                "kuantiti": 2,
            }),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);
    let id = r.json["id"].as_str().unwrap().to_string();
    assert_eq!(r.json["status"], "AKTIF");

    let list = c.get("/api/inventori/aset?q=Laptop&status=AKTIF").await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.json);
    assert_eq!(list.json["total"], 1);

    let up = c
        .patch(
            &format!("/api/inventori/aset/{id}"),
            json!({
                "nama": "Laptop Ujian V2",
                "kuantiti": 3,
            }),
        )
        .await;
    assert_eq!(up.status, StatusCode::OK, "{}", up.json);
    assert_eq!(up.json["nama"], "Laptop Ujian V2");
    assert_eq!(up.json["kuantiti"], 3);

    let del = c.delete(&format!("/api/inventori/aset/{id}")).await;
    assert_eq!(del.status, StatusCode::NO_CONTENT, "{}", del.json);

    let list2 = c.get("/api/inventori/aset?q=AST-U01").await;
    assert_eq!(list2.json["total"], 0);
}

#[sqlx::test(migrations = "../../crates/samara_core/migrations")]
async fn inventori_gate_when_disabled(db: PgPool) {
    let app = boot(db).await;
    let mut c = app.logged_in("gate@ujian.test", "SUPER_ADMIN").await;

    assert_eq!(c.get("/api/inventori/aset").await.status, StatusCode::OK);

    let off = c
        .patch("/api/admin/modules/inventori", json!({"is_enabled": false}))
        .await;
    assert_eq!(off.status, StatusCode::OK, "{}", off.json);
    assert_eq!(
        c.get("/api/inventori/aset").await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(c.get("/inventori").await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../../crates/samara_core/migrations")]
async fn peminjaman_flow_updates_aset_status(db: PgPool) {
    let app = boot(db).await;
    let mut c = app.logged_in("pinjam@ujian.test", "PEGAWAI").await;

    let aset = c
        .post(
            "/api/inventori/aset",
            json!({
                "kod": "AST-P01",
                "nama": "Projektor",
                "status": "AKTIF",
            }),
        )
        .await;
    assert_eq!(aset.status, StatusCode::CREATED, "{}", aset.json);
    let aset_id = aset.json["id"].as_str().unwrap().to_string();

    let tersedia = c.get("/api/peminjaman/aset-tersedia").await;
    assert_eq!(tersedia.status, StatusCode::OK);
    assert!(tersedia
        .json
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["kod"] == "AST-P01"));

    // Pinjam segera — terus kunci aset
    let pinjam = c
        .post(
            "/api/peminjaman",
            json!({
                "aset_id": aset_id,
                "peminjam": "Ali Bin Abu",
                "jabatan": "IT",
                "tarikh_jangka_pulang": "2030-01-15",
                "segera": true,
            }),
        )
        .await;
    assert_eq!(pinjam.status, StatusCode::CREATED, "{}", pinjam.json);
    let pid = pinjam.json["id"].as_str().unwrap().to_string();
    assert_eq!(pinjam.json["status"], "DIPINJAM");
    assert_eq!(pinjam.json["aset_kod"], "AST-P01");

    let aset_now = c.get(&format!("/api/inventori/aset/{aset_id}")).await;
    assert_eq!(aset_now.json["status"], "DIPINJAM");

    // Tidak boleh tempah/pinjam semula aset yang sama
    let dup = c
        .post(
            "/api/peminjaman",
            json!({
                "aset_id": aset_id,
                "peminjam": "Siti",
            }),
        )
        .await;
    assert_eq!(dup.status, StatusCode::BAD_REQUEST, "{}", dup.json);

    let pulang = c
        .patch(
            &format!("/api/peminjaman/{pid}"),
            json!({
                "status": "DIPULANGKAN",
            }),
        )
        .await;
    assert_eq!(pulang.status, StatusCode::OK, "{}", pulang.json);
    assert_eq!(pulang.json["status"], "DIPULANGKAN");
    assert!(pulang.json["tarikh_pulang"].as_str().is_some());

    let aset_back = c.get(&format!("/api/inventori/aset/{aset_id}")).await;
    assert_eq!(aset_back.json["status"], "AKTIF");

    let jejak = c.get(&format!("/api/peminjaman/{pid}/tindakan")).await;
    assert_eq!(jejak.status, StatusCode::OK, "{}", jejak.json);
    assert!(jejak.json["data"].as_array().unwrap().len() >= 2);

    let del_ok = c.delete(&format!("/api/peminjaman/{pid}")).await;
    assert_eq!(del_ok.status, StatusCode::NO_CONTENT, "{}", del_ok.json);
}

#[sqlx::test(migrations = "../../crates/samara_core/migrations")]
async fn peminjaman_tempahan_kelulusan_flow(db: PgPool) {
    let app = boot(db).await;
    let mut c = app.logged_in("tempah@ujian.test", "PEGAWAI").await;

    let aset = c
        .post(
            "/api/inventori/aset",
            json!({
                "kod": "AST-T01", "nama": "Speaker", "status": "AKTIF",
            }),
        )
        .await;
    let aset_id = aset.json["id"].as_str().unwrap().to_string();

    let tempah = c
        .post(
            "/api/peminjaman",
            json!({
                "aset_id": aset_id, "peminjam": "Siti", "jabatan": "HR",
            }),
        )
        .await;
    assert_eq!(tempah.status, StatusCode::CREATED, "{}", tempah.json);
    let pid = tempah.json["id"].as_str().unwrap().to_string();
    assert_eq!(tempah.json["status"], "TEMPAHAN");
    // Tempahan tidak kunci aset
    assert_eq!(
        c.get(&format!("/api/inventori/aset/{aset_id}")).await.json["status"],
        "AKTIF"
    );

    let lulus = c
        .patch(
            &format!("/api/peminjaman/{pid}"),
            json!({
                "status": "DILULUSKAN", "catatan_tindakan": "OK",
            }),
        )
        .await;
    assert_eq!(lulus.status, StatusCode::OK, "{}", lulus.json);
    assert_eq!(lulus.json["status"], "DILULUSKAN");

    // Tidak boleh terus pulang dari DILULUSKAN
    let bad = c
        .patch(
            &format!("/api/peminjaman/{pid}"),
            json!({
                "status": "DIPULANGKAN",
            }),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{}", bad.json);

    let serah = c
        .patch(
            &format!("/api/peminjaman/{pid}"),
            json!({
                "status": "DIPINJAM",
            }),
        )
        .await;
    assert_eq!(serah.status, StatusCode::OK, "{}", serah.json);
    assert_eq!(serah.json["status"], "DIPINJAM");
    assert_eq!(
        c.get(&format!("/api/inventori/aset/{aset_id}")).await.json["status"],
        "DIPINJAM"
    );

    let pulang = c
        .patch(
            &format!("/api/peminjaman/{pid}"),
            json!({
                "status": "DIPULANGKAN",
            }),
        )
        .await;
    assert_eq!(pulang.status, StatusCode::OK, "{}", pulang.json);
    assert_eq!(
        c.get(&format!("/api/inventori/aset/{aset_id}")).await.json["status"],
        "AKTIF"
    );
}

#[sqlx::test(migrations = "../../crates/samara_core/migrations")]
async fn peminjaman_cannot_delete_while_active(db: PgPool) {
    let app = boot(db).await;
    let mut c = app.logged_in("batal@ujian.test", "SUPER_ADMIN").await;

    let aset = c
        .post(
            "/api/inventori/aset",
            json!({
                "kod": "AST-B01", "nama": "Kamera",
            }),
        )
        .await;
    let aset_id = aset.json["id"].as_str().unwrap().to_string();

    let pinjam = c
        .post(
            "/api/peminjaman",
            json!({
                "aset_id": aset_id, "peminjam": "Ahmad",
            }),
        )
        .await;
    let pid = pinjam.json["id"].as_str().unwrap().to_string();
    assert_eq!(pinjam.json["status"], "TEMPAHAN");

    assert_eq!(
        c.delete(&format!("/api/peminjaman/{pid}")).await.status,
        StatusCode::BAD_REQUEST
    );

    let batal = c
        .patch(
            &format!("/api/peminjaman/{pid}"),
            json!({
                "status": "DIBATALKAN",
            }),
        )
        .await;
    assert_eq!(batal.status, StatusCode::OK, "{}", batal.json);

    let aset_back = c.get(&format!("/api/inventori/aset/{aset_id}")).await;
    assert_eq!(aset_back.json["status"], "AKTIF");
}
#[sqlx::test(migrations = "../../crates/samara_core/migrations")]
async fn inventori_writes_audit_trail(db: PgPool) {
    let app = boot(db.clone()).await;
    let mut c = app.logged_in("audit@ujian.test", "SUPER_ADMIN").await;

    let r = c
        .post(
            "/api/inventori/aset",
            json!({
                "kod": "AST-AUD", "nama": "Monitor",
            }),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);
    let id = r.json["id"].as_str().unwrap().to_string();

    let (n,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM audit_trails WHERE module = 'INVENTORI' AND action = 'CREATE'
         AND entity = $1",
    )
    .bind(format!("inventori_aset/{id}"))
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(n, 1);

    assert_eq!(
        c.patch(
            &format!("/api/inventori/aset/{id}"),
            json!({"nama": "Monitor 2"})
        )
        .await
        .status,
        StatusCode::OK
    );
    assert_eq!(
        c.delete(&format!("/api/inventori/aset/{id}")).await.status,
        StatusCode::NO_CONTENT
    );

    let (n_all,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM audit_trails WHERE module = 'INVENTORI'
         AND action = ANY(ARRAY['CREATE','UPDATE','DELETE'])",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert!(n_all >= 3, "dijangka ≥3 jejak audit, dapat {n_all}");
}

#[sqlx::test(migrations = "../../crates/samara_core/migrations")]
async fn awam_aduan_own_and_dokumen_awam_only(db: PgPool) {
    let app = boot(db.clone()).await;
    let mut peg = app.logged_in("peg-awam@ujian.test", "PEGAWAI").await;
    let mut luar = app
        .logged_in("luar-aduan@ujian.test", "PENGGUNA_LUARAN")
        .await;

    // Dokumen: awam baca AWAM+AKTIF sahaja; tidak boleh tulis
    let dok_awam = peg
        .post(
            "/api/dokumen",
            json!({
                "tajuk": "Panduan Awam", "skop": "AWAM", "status": "AKTIF",
                "fail_url": "https://example.test/panduan.pdf",
            }),
        )
        .await;
    assert_eq!(dok_awam.status, StatusCode::CREATED, "{}", dok_awam.json);
    let dok_id = dok_awam.json["id"].as_str().unwrap().to_string();

    let dok_dalam = peg
        .post(
            "/api/dokumen",
            json!({
                "tajuk": "Memo Dalaman", "skop": "DALAMAN", "status": "AKTIF",
            }),
        )
        .await;
    assert_eq!(dok_dalam.status, StatusCode::CREATED, "{}", dok_dalam.json);
    let dalam_id = dok_dalam.json["id"].as_str().unwrap().to_string();

    let list_luar = luar.get("/api/dokumen").await;
    assert_eq!(list_luar.status, StatusCode::OK, "{}", list_luar.json);
    assert_eq!(list_luar.json["boleh_urus"], false);
    assert_eq!(list_luar.json["total"], 1);
    assert_eq!(list_luar.json["data"][0]["tajuk"], "Panduan Awam");
    assert_eq!(
        luar.get(&format!("/api/dokumen/{dok_id}")).await.status,
        StatusCode::OK
    );
    assert_eq!(
        luar.get(&format!("/api/dokumen/{dalam_id}")).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        luar.post("/api/dokumen", json!({ "tajuk": "Hack" }))
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    // Aduan: awam hantar sendiri; tidak nampak aduan orang lain; tidak boleh urus status
    let aduan = luar
        .post(
            "/api/aduan",
            json!({
                "tajuk": "Lampu rosak", "perihal": "Di tingkat 2", "kategori": "ASET",
            }),
        )
        .await;
    assert_eq!(aduan.status, StatusCode::CREATED, "{}", aduan.json);
    let aid = aduan.json["id"].as_str().unwrap().to_string();
    assert_eq!(aduan.json["status"], "BARU");

    let peg_aduan = peg
        .post(
            "/api/aduan",
            json!({
                "tajuk": "Aduan Pegawai", "perihal": "Dalam", "kategori": "LAIN",
            }),
        )
        .await;
    assert_eq!(peg_aduan.status, StatusCode::CREATED, "{}", peg_aduan.json);
    let peg_aid = peg_aduan.json["id"].as_str().unwrap().to_string();

    let list_a = luar.get("/api/aduan").await;
    assert_eq!(list_a.status, StatusCode::OK, "{}", list_a.json);
    assert_eq!(list_a.json["boleh_urus"], false);
    assert_eq!(list_a.json["boleh_hantar"], true);
    assert_eq!(list_a.json["total"], 1);
    assert_eq!(list_a.json["data"][0]["tajuk"], "Lampu rosak");
    assert_eq!(
        luar.get(&format!("/api/aduan/{peg_aid}")).await.status,
        StatusCode::FORBIDDEN
    );

    assert_eq!(
        luar.patch(
            &format!("/api/aduan/{aid}"),
            json!({
                "status": "SELESAI",
            })
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    let edit_ok = luar
        .patch(
            &format!("/api/aduan/{aid}"),
            json!({
                "perihal": "Di tingkat 2 — dikemas kini",
            }),
        )
        .await;
    assert_eq!(edit_ok.status, StatusCode::OK, "{}", edit_ok.json);

    // Pegawai proses → awam tak boleh edit/padam lagi
    let proses = peg
        .patch(
            &format!("/api/aduan/{aid}"),
            json!({
                "status": "SEDANG_DIPROSES", "balasan": "Sedang disemak",
            }),
        )
        .await;
    assert_eq!(proses.status, StatusCode::OK, "{}", proses.json);
    assert_eq!(
        luar.patch(
            &format!("/api/aduan/{aid}"),
            json!({
                "perihal": "cuba ubah",
            })
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        luar.delete(&format!("/api/aduan/{aid}")).await.status,
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test(migrations = "../../crates/samara_core/migrations")]
async fn awam_peminjaman_own_tempahan(db: PgPool) {
    let app = boot(db.clone()).await;
    let mut peg = app.logged_in("peg-pinjam@ujian.test", "PEGAWAI").await;
    let mut luar = app
        .logged_in("luar-pinjam@ujian.test", "PENGGUNA_LUARAN")
        .await;

    let aset = peg
        .post(
            "/api/inventori/aset",
            json!({
                "kod": "AW-PJ-01", "nama": "Projektor Awam", "status": "AKTIF",
            }),
        )
        .await;
    assert_eq!(aset.status, StatusCode::CREATED, "{}", aset.json);
    let aset_id = aset.json["id"].as_str().unwrap().to_string();

    // Awam boleh senarai (kosong) + aset tersedia
    let list0 = luar.get("/api/peminjaman").await;
    assert_eq!(list0.status, StatusCode::OK, "{}", list0.json);
    assert_eq!(list0.json["boleh_urus"], false);
    assert_eq!(list0.json["boleh_hantar"], true);

    let tersedia = luar.get("/api/peminjaman/aset-tersedia").await;
    assert_eq!(tersedia.status, StatusCode::OK, "{}", tersedia.json);

    // Tempahan sendiri
    let tempah = luar
        .post(
            "/api/peminjaman",
            json!({
                "aset_id": aset_id,
                "peminjam": "Diabaikan",
                "tarikh_jangka_pulang": "2030-01-15",
                "segera": true, // diabaikan untuk awam
            }),
        )
        .await;
    assert_eq!(tempah.status, StatusCode::CREATED, "{}", tempah.json);
    assert_eq!(tempah.json["status"], "TEMPAHAN");
    let pid = tempah.json["id"].as_str().unwrap().to_string();
    assert_ne!(tempah.json["peminjam"], "Diabaikan");

    // Pegawai buat tempahan lain — awam tak nampak
    let aset2 = peg
        .post(
            "/api/inventori/aset",
            json!({
                "kod": "AW-PJ-02", "nama": "Laptop Dalaman", "status": "AKTIF",
            }),
        )
        .await;
    let aset2_id = aset2.json["id"].as_str().unwrap().to_string();
    let peg_t = peg
        .post(
            "/api/peminjaman",
            json!({
                "aset_id": aset2_id, "peminjam": "Pegawai A",
            }),
        )
        .await;
    assert_eq!(peg_t.status, StatusCode::CREATED, "{}", peg_t.json);
    let peg_pid = peg_t.json["id"].as_str().unwrap().to_string();

    let list_a = luar.get("/api/peminjaman").await;
    assert_eq!(list_a.json["total"], 1);
    assert_eq!(
        luar.get(&format!("/api/peminjaman/{peg_pid}")).await.status,
        StatusCode::FORBIDDEN
    );

    // Awam tidak boleh lulus
    assert_eq!(
        luar.patch(
            &format!("/api/peminjaman/{pid}"),
            json!({ "status": "DILULUSKAN" })
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );

    // Boleh batal sendiri
    let batal = luar
        .patch(
            &format!("/api/peminjaman/{pid}"),
            json!({ "status": "DIBATALKAN" }),
        )
        .await;
    assert_eq!(batal.status, StatusCode::OK, "{}", batal.json);
    assert_eq!(batal.json["status"], "DIBATALKAN");

    // Ringkasan portal
    let ring = luar.get("/api/portal/ringkasan").await;
    assert_eq!(ring.status, StatusCode::OK, "{}", ring.json);
    assert!(ring.json["peminjaman"]["jumlah"].as_i64().unwrap() >= 1);
}

#[sqlx::test(migrations = "../../crates/samara_core/migrations")]
async fn domain_perms_forbid_luaran_and_allow_lihat_only(db: PgPool) {
    let app = boot(db.clone()).await;

    // Inventori kekal 403; peminjaman dibenarkan (lihat+hantar) selepas portal awam
    let mut luar = app.logged_in("luar@ujian.test", "PENGGUNA_LUARAN").await;
    assert_eq!(
        luar.get("/api/inventori/aset").await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(luar.get("/api/peminjaman").await.status, StatusCode::OK);

    // Role lihat-sahaja: boleh baca, tidak boleh tulis
    sqlx::query(
        "INSERT INTO roles (kod, label, tahap, kebenaran)
         VALUES ('PEMBACA_INV', 'Pembaca Inventori', 10, ARRAY['inventori.lihat'])
         ON CONFLICT (kod) DO UPDATE SET kebenaran = ARRAY['inventori.lihat']",
    )
    .execute(&db)
    .await
    .unwrap();

    let mut baca = app.logged_in("baca@ujian.test", "PEMBACA_INV").await;
    assert_eq!(baca.get("/api/inventori/aset").await.status, StatusCode::OK);
    assert_eq!(
        baca.post(
            "/api/inventori/aset",
            json!({
                "kod": "X", "nama": "Ditolak",
            })
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test(migrations = "../../crates/samara_core/migrations")]
async fn laporan_crud_search_csv_and_audit(db: PgPool) {
    let app = boot(db.clone()).await;
    let mut c = app.logged_in("lap@ujian.test", "SUPER_ADMIN").await;

    let r = c
        .post(
            "/api/laporan/rekod",
            json!({
                "kod": "LAP-U01",
                "nama": "Laporan Bulanan IT",
                "jenis": "BULANAN",
                "tempoh": "Jan 2026",
                "status": "AKTIF",
            }),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);
    let id = r.json["id"].as_str().unwrap().to_string();
    assert_eq!(r.json["jenis"], "BULANAN");
    assert_eq!(r.json["tempoh"], "Jan 2026");

    let dup = c
        .post(
            "/api/laporan/rekod",
            json!({
                "kod": "LAP-U01", "nama": "Duplikat",
            }),
        )
        .await;
    assert_eq!(dup.status, StatusCode::CONFLICT, "{}", dup.json);

    let list = c.get("/api/laporan/rekod?q=Bulanan&jenis=BULANAN").await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.json);
    assert_eq!(list.json["total"], 1);

    let up = c
        .patch(
            &format!("/api/laporan/rekod/{id}"),
            json!({
                "status": "ARKIB",
                "nama": "Laporan Bulanan IT (arkib)",
            }),
        )
        .await;
    assert_eq!(up.status, StatusCode::OK, "{}", up.json);
    assert_eq!(up.json["status"], "ARKIB");

    let csv = c.get("/api/laporan/rekod/export.csv?jenis=BULANAN").await;
    assert_eq!(csv.status, StatusCode::OK, "{}", csv.json);
    // Client parses JSON when possible; CSV body may be Null — check status only.
    // Re-fetch via raw would need Body; status OK is enough with gate.

    let (n,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM audit_trails WHERE module = 'LAPORAN'
         AND action = ANY(ARRAY['CREATE','UPDATE'])",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert!(n >= 2, "audit LAPORAN dijangka ≥2, dapat {n}");

    assert_eq!(
        c.delete(&format!("/api/laporan/rekod/{id}")).await.status,
        StatusCode::NO_CONTENT
    );
}

#[sqlx::test(migrations = "../../crates/samara_core/migrations")]
async fn laporan_gate_and_lihat_only(db: PgPool) {
    let app = boot(db.clone()).await;
    let mut admin = app.logged_in("lap-gate@ujian.test", "SUPER_ADMIN").await;
    assert_eq!(admin.get("/api/laporan/rekod").await.status, StatusCode::OK);

    let off = admin
        .patch("/api/admin/modules/laporan", json!({"is_enabled": false}))
        .await;
    assert_eq!(off.status, StatusCode::OK, "{}", off.json);
    assert_eq!(
        admin.get("/api/laporan/rekod").await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(admin.get("/laporan").await.status, StatusCode::NOT_FOUND);

    let on = admin
        .patch("/api/admin/modules/laporan", json!({"is_enabled": true}))
        .await;
    assert_eq!(on.status, StatusCode::OK, "{}", on.json);

    sqlx::query(
        "INSERT INTO roles (kod, label, tahap, kebenaran)
         VALUES ('PEMBACA_LAP', 'Pembaca Laporan', 10, ARRAY['laporan.lihat'])
         ON CONFLICT (kod) DO UPDATE SET kebenaran = ARRAY['laporan.lihat']",
    )
    .execute(&db)
    .await
    .unwrap();

    let mut baca = app.logged_in("lap-baca@ujian.test", "PEMBACA_LAP").await;
    assert_eq!(baca.get("/api/laporan/rekod").await.status, StatusCode::OK);
    assert_eq!(
        baca.post(
            "/api/laporan/rekod",
            json!({
                "kod": "X", "nama": "Ditolak",
            })
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test(migrations = "../../crates/samara_core/migrations")]
async fn cari_global_across_modules(db: PgPool) {
    let app = boot(db.clone()).await;
    let mut c = app.logged_in("cari@ujian.test", "SUPER_ADMIN").await;

    assert_eq!(c.get("/api/cari?q=a").await.status, StatusCode::OK);
    let short = c.get("/api/cari?q=a").await;
    assert!(short.json["results"].as_array().unwrap().is_empty());
    assert!(short.json["ralat"].as_str().unwrap().contains("2"));

    let inv = c
        .post(
            "/api/inventori/aset",
            json!({
                "kod": "AST-CARI", "nama": "Projektor GlobalX", "kategori": "AV",
            }),
        )
        .await;
    assert_eq!(inv.status, StatusCode::CREATED, "{}", inv.json);

    let lap = c
        .post(
            "/api/laporan/rekod",
            json!({
                "kod": "LAP-CARI", "nama": "Laporan GlobalX Q1", "jenis": "ADHOC",
            }),
        )
        .await;
    assert_eq!(lap.status, StatusCode::CREATED, "{}", lap.json);

    let hit = c.get("/api/cari?q=GlobalX").await;
    assert_eq!(hit.status, StatusCode::OK, "{}", hit.json);
    let results = hit.json["results"].as_array().unwrap();
    assert!(results.len() >= 2, "{}", hit.json);
    let sumber: Vec<&str> = results
        .iter()
        .filter_map(|r| r["sumber"].as_str())
        .collect();
    assert!(sumber.contains(&"inventori"), "{sumber:?}");
    assert!(sumber.contains(&"laporan"), "{sumber:?}");

    // Tanpa kebenaran domain → counts kosong / tiada inventori
    sqlx::query(
        "INSERT INTO roles (kod, label, tahap, kebenaran)
         VALUES ('PEMBACA_LAP2', 'Pembaca Lap 2', 10, ARRAY['laporan.lihat'])
         ON CONFLICT (kod) DO UPDATE SET kebenaran = ARRAY['laporan.lihat']",
    )
    .execute(&db)
    .await
    .unwrap();
    let mut baca = app.logged_in("cari-baca@ujian.test", "PEMBACA_LAP2").await;
    let only_lap = baca.get("/api/cari?q=GlobalX").await;
    assert_eq!(only_lap.status, StatusCode::OK, "{}", only_lap.json);
    let sumber2: Vec<&str> = only_lap.json["results"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|r| r["sumber"].as_str())
        .collect();
    assert!(sumber2.iter().all(|s| *s == "laporan"), "{sumber2:?}");
    assert!(!sumber2.is_empty());
}

#[sqlx::test(migrations = "../../crates/samara_core/migrations")]
async fn integration_api_key_and_openapi(db: PgPool) {
    let app = boot(db.clone()).await;
    let mut admin = app.logged_in("integ-admin@ujian.test", "SUPER_ADMIN").await;
    let mut pegawai = app.logged_in("integ-pegawai@ujian.test", "PEGAWAI").await;

    let docs = admin.get("/api/openapi.json").await;
    assert_eq!(docs.status, StatusCode::OK);
    assert_eq!(docs.json["openapi"], "3.0.3");

    let ui = admin.get("/docs-api").await;
    assert_eq!(ui.status, StatusCode::OK);

    // Fasa A: OpenAPI JSON 403; halaman docs HTML redirect (bukan Super Admin)
    assert_eq!(
        pegawai.get("/api/openapi.json").await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(pegawai.get("/docs-api").await.status, StatusCode::SEE_OTHER);

    let created = admin
        .post(
            "/api/admin/integration/clients",
            json!({
                "kod": "HRMIS",
                "nama": "Sistem HRMIS",
                "skop": ["inventori.baca", "aduan.baca", "aduan.tulis"],
            }),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.json);
    let key = created.json["api_key"].as_str().unwrap().to_string();
    assert!(key.starts_with("smk_"), "{key}");

    let mut api = app.client();
    let ping = api.get_api_key("/api/integration/v1/ping", &key).await;
    assert_eq!(ping.status, StatusCode::OK, "{}", ping.json);
    assert_eq!(ping.json["client"], "HRMIS");

    let _ = admin
        .post(
            "/api/inventori/aset",
            json!({
                "kod": "INT-01", "nama": "Aset Integrasi", "status": "AKTIF",
            }),
        )
        .await;

    let inv = api
        .get_api_key("/api/integration/v1/inventori/aset?q=INT-01", &key)
        .await;
    assert_eq!(inv.status, StatusCode::OK, "{}", inv.json);
    assert!(inv.json["total"].as_i64().unwrap_or(0) >= 1);

    let ad = api
        .post_api_key(
            "/api/integration/v1/aduan",
            &key,
            json!({
                "tajuk": "Aduan dari HRMIS", "perihal": "Ujian integrasi", "kategori": "LAIN",
            }),
        )
        .await;
    assert_eq!(ad.status, StatusCode::CREATED, "{}", ad.json);
    assert_eq!(ad.json["status"], "BARU");

    let bad = api
        .get_api_key("/api/integration/v1/ping", "smk_invalid_key_xxxxx")
        .await;
    assert_eq!(bad.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "../../crates/samara_core/migrations")]
async fn aduan_rejects_javascript_lampiran_url(db: PgPool) {
    let app = boot(db).await;
    let mut c = app.logged_in("aduan-xss@ujian.test", "PEGAWAI").await;

    let r = c
        .post(
            "/api/aduan",
            json!({
                "tajuk": "Ujian XSS URL",
                "perihal": "Tidak boleh javascript",
                "kategori": "LAIN",
                "lampiran_url": "javascript:alert(1)"
            }),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.json);

    let ok = c
        .post(
            "/api/aduan",
            json!({
                "tajuk": "Ujian HTTPS URL",
                "perihal": "URL selamat",
                "kategori": "LAIN",
                "lampiran_url": "https://example.com/fail.pdf"
            }),
        )
        .await;
    assert_eq!(ok.status, StatusCode::CREATED, "{}", ok.json);
}

#[sqlx::test(migrations = "../../crates/samara_core/migrations")]
async fn jabatan_scope_inventori_unit_a_vs_b(db: PgPool) {
    let app = boot(db).await;
    app.make_user("unit-a@ujian.test", "PEGAWAI").await;
    app.set_jabatan("unit-a@ujian.test", Some("Unit A")).await;
    let mut a = {
        let mut c = app.client();
        assert_eq!(
            c.login("unit-a@ujian.test", STRONG_PW).await.status,
            StatusCode::OK
        );
        c
    };

    app.make_user("unit-b@ujian.test", "PEGAWAI").await;
    app.set_jabatan("unit-b@ujian.test", Some("Unit B")).await;
    let mut b = {
        let mut c = app.client();
        assert_eq!(
            c.login("unit-b@ujian.test", STRONG_PW).await.status,
            StatusCode::OK
        );
        c
    };

    let ca = a
        .post(
            "/api/inventori/aset",
            json!({ "kod": "UA-01", "nama": "Aset Unit A", "status": "AKTIF" }),
        )
        .await;
    assert_eq!(ca.status, StatusCode::CREATED, "{}", ca.json);

    let cb = b
        .post(
            "/api/inventori/aset",
            json!({ "kod": "UB-01", "nama": "Aset Unit B", "status": "AKTIF" }),
        )
        .await;
    assert_eq!(cb.status, StatusCode::CREATED, "{}", cb.json);

    let la = a.get("/api/inventori/aset?q=UA-01").await;
    assert_eq!(la.status, StatusCode::OK, "{}", la.json);
    assert_eq!(la.json["total"], 1);

    let cross = a.get("/api/inventori/aset?q=UB-01").await;
    assert_eq!(cross.status, StatusCode::OK, "{}", cross.json);
    assert_eq!(
        cross.json["total"], 0,
        "Unit A tidak patut nampak aset Unit B"
    );

    let mut super_c = app.logged_in("super-skop@ujian.test", "SUPER_ADMIN").await;
    let all = super_c.get("/api/inventori/aset?q=U").await;
    assert_eq!(all.status, StatusCode::OK, "{}", all.json);
    assert!(all.json["total"].as_i64().unwrap_or(0) >= 2);
}

#[sqlx::test(migrations = "../../crates/samara_core/migrations")]
async fn dokumen_upload_fail_sebenar(db: PgPool) {
    let upload_root = std::env::temp_dir().join(format!("samara_dok_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&upload_root).unwrap();
    std::env::set_var("UPLOAD_DIR", &upload_root);

    let app = boot(db).await;
    let mut peg = app.logged_in("dok-up@ujian.test", "PEGAWAI").await;

    let pdf = b"%PDF-1.4 ujian dokumen";
    let up = peg
        .post_multipart_file("/api/dokumen/upload", "panduan.pdf", pdf)
        .await;
    assert_eq!(up.status, StatusCode::OK, "{}", up.json);
    let stored = up.json["value"].as_str().expect("value").to_string();
    let url = up.json["url"].as_str().expect("url").to_string();
    assert!(url.ends_with(&stored));

    let created = peg
        .post(
            "/api/dokumen",
            json!({
                "tajuk": "Panduan Muat Naik",
                "skop": "AWAM",
                "status": "AKTIF",
                "fail_nama": stored,
                "fail_url": url,
            }),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.json);
    assert_eq!(created.json["fail_url"], url);

    let dl = peg.get(&url).await;
    assert_eq!(dl.status, StatusCode::OK, "{}", dl.json);

    // Luaran boleh muat turun AWAM+AKTIF
    let mut luar = app
        .logged_in("dok-luar@ujian.test", "PENGGUNA_LUARAN")
        .await;
    let dl_luar = luar.get(&url).await;
    assert_eq!(dl_luar.status, StatusCode::OK, "{}", dl_luar.json);

    // Extensi/isi tidak sepadan ditolak
    let bad = peg
        .post_multipart_file("/api/dokumen/upload", "palsu.pdf", b"bukan pdf")
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{}", bad.json);

    let _ = std::fs::remove_dir_all(&upload_root);
}

#[sqlx::test(migrations = "../../crates/samara_core/migrations")]
async fn dokumen_dalaman_skop_unit_a_vs_b(db: PgPool) {
    let upload_root = std::env::temp_dir().join(format!("samara_dok_d_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&upload_root).unwrap();
    std::env::set_var("UPLOAD_DIR", &upload_root);

    let app = boot(db).await;
    app.make_user("dok-a@ujian.test", "PEGAWAI").await;
    app.set_jabatan("dok-a@ujian.test", Some("Unit A")).await;
    let mut a = {
        let mut c = app.client();
        assert_eq!(
            c.login("dok-a@ujian.test", STRONG_PW).await.status,
            StatusCode::OK
        );
        c
    };
    app.make_user("dok-b@ujian.test", "PEGAWAI").await;
    app.set_jabatan("dok-b@ujian.test", Some("Unit B")).await;
    let mut b = {
        let mut c = app.client();
        assert_eq!(
            c.login("dok-b@ujian.test", STRONG_PW).await.status,
            StatusCode::OK
        );
        c
    };

    let up = a
        .post_multipart_file("/api/dokumen/upload", "memo.pdf", b"%PDF-1.4 dalaman")
        .await;
    assert_eq!(up.status, StatusCode::OK, "{}", up.json);
    let stored = up.json["value"].as_str().unwrap().to_string();
    let url = up.json["url"].as_str().unwrap().to_string();
    let created = a
        .post(
            "/api/dokumen",
            json!({
                "tajuk": "Memo Unit A",
                "skop": "DALAMAN",
                "status": "AKTIF",
                "fail_nama": stored,
                "fail_url": url,
            }),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.json);

    assert_eq!(a.get(&url).await.status, StatusCode::OK);
    assert_eq!(
        b.get(&url).await.status,
        StatusCode::NOT_FOUND,
        "Unit B tidak patut muat turun DALAMAN Unit A"
    );

    let _ = std::fs::remove_dir_all(&upload_root);
}
