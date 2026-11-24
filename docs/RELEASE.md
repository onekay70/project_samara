# Release checklist — SAMARA

Guna sebelum promote binary/produk ke staging atau produksi. Rujuk juga [DEPLOY.md](./DEPLOY.md).

## 1. Kod & ujian

- [ ] GitHub Actions **CI / Check & test** hijau pada commit yang akan di-promote
- [ ] `cargo test -p samara_core --lib`
- [ ] `cargo test -p samara_core --tests` (termasuk `roles`)
- [ ] `cargo test -p samara --test domain_modules`
- [ ] `cargo build -p samara --release` (atau artifact CI)
- [ ] Working tree bersih / tag versi dicatat (`samara_core` semver dalam `CHANGELOG.md`)

## 2. Konfigurasi persekitaran

- [ ] `.env` daripada `.env.example` — **bukan** fail contoh dalam repo
- [ ] `DATABASE_URL` unik untuk app ini (jangan kongsi dengan demo / app lain)
- [ ] `ALLOWED_ORIGIN` sepadan dengan URL awam
- [ ] `SESSION_SECURE=true` di HTTPS
- [ ] `CAPTCHA_SECRET` ≥16 aksara, tetap merentas restart
- [ ] `ADMIN_EMEL` / `ADMIN_PASSWORD` kuat; tukar password selepas seed pertama
- [ ] `TRUST_PROXY` hanya jika di belakang reverse proxy yang dipercayai
- [ ] SMTP diisi jika mel pengeluaran diperlukan

## 3. Migrasi & boot

- [ ] Boot sekali: log `Migrasi selesai` tanpa ralat
- [ ] Enjin: jadual `_sqlx_migrations`; domain: `_samara_app_migrations`
- [ ] Super Admin boleh log masuk; modul domain nampak di sidebar
- [ ] `/admin/modules` — enable/disable tanpa restart

## 4. Smoke HTTP

- [ ] `GET /health` → `{"status":"ok","engine":"…"}`
- [ ] `GET /health/ready` → `database: ok` (503 jika DB mati)
- [ ] Log masuk + CAPTCHA (Super Admin / Pegawai / Pengguna Luaran)
- [ ] Dashboard: ringkasan inventori / peminjaman / aduan / penyelenggaraan
- [ ] Inventori: CRUD ringkas + eksport CSV
- [ ] Peminjaman: **tempahan → lulus → serah → pulang**; pinjam segera (`segera`); jejak tindakan; notifikasi lewat
- [ ] Aduan: pegawai urus status; awam hantar + edit/batal sendiri semasa `BARU` sahaja
- [ ] Dokumen: pegawai CRUD; awam baca **AWAM+AKTIF** sahaja (tiada tulis)
- [ ] Carian global `/cari` merentas modul yang dibenarkan
- [ ] Laporan: CRUD + tapis jenis + eksport CSV
- [ ] Audit trail rekod CREATE/UPDATE (admin); `/admin/audit` ringkas 24j + eksport CSV
- [ ] Mail logs: status SUCCESS/FAILED + eksport CSV
- [ ] Pengguna luaran **tidak** boleh Inventori/Peminjaman/Laporan API

## 5. Deploy

- [ ] Reverse proxy → app; probe liveness `/health`, readiness `/health/ready`
- [ ] Log / metrik asas tersedia
- [ ] Backup DB dijadualkan
- [ ] Rollback: binary lama + DB restore (migrasi maju sahaja; tiada down migration automatik)

## 6. Selepas release

- [ ] Semak log ralat 15–30 min pertama
- [ ] Catat tag/commit dalam changelog operasi dalaman
- [ ] Tutup atau kemas kini isu yang disertakan dalam release
