# Release checklist — SAMARA

Guna sebelum promote binary/produk ke staging atau produksi. Rujuk juga [DEPLOY.md](./DEPLOY.md).

## 1. Kod & ujian

- [ ] GitHub Actions **CI / Check & test** hijau pada commit yang akan di-promote
- [x] `cargo test -p samara_core --lib` (disahkan Fasa J)
- [ ] `cargo test -p samara_core --tests` (termasuk `roles`)
- [ ] `cargo test -p samara --test domain_modules`
- [x] `cargo build -p samara --release` (atau artifact CI) — disahkan Fasa J
- [x] Working tree bersih / tag versi dicatat (`samara_core` semver dalam `CHANGELOG.md`)

## 2. Konfigurasi persekitaran

- [ ] `.env` daripada `.env.example` — **bukan** fail contoh dalam repo
- [ ] `DATABASE_URL` unik untuk app ini (jangan kongsi dengan demo / app lain)
- [ ] `ALLOWED_ORIGIN` sepadan dengan URL awam
- [ ] `SESSION_SECURE=true` di HTTPS (boot gagal jika `ALLOWED_ORIGIN` https tanpa ini)
- [ ] `CAPTCHA_SECRET` ≥16 aksara, tetap merentas restart
- [ ] `INTEGRATION_SECRET_KEY` ≥32 aksara (wajib dengan `SESSION_SECURE`)
- [ ] `ADMIN_EMEL` / `ADMIN_PASSWORD` kuat; tukar password selepas seed pertama
- [ ] `TRUST_PROXY` hanya jika di belakang reverse proxy yang dipercayai
- [ ] SMTP diisi jika mel pengeluaran diperlukan

## 3. Migrasi & boot

- [x] Boot sekali: log `Migrasi selesai` tanpa ralat
- [ ] Enjin: jadual `_sqlx_migrations`; domain: `_samara_app_migrations`
- [ ] Super Admin boleh log masuk; modul domain nampak di sidebar
- [ ] `/admin/modules` — enable/disable tanpa restart

## 4. Smoke HTTP

Disahkan lokal pada `127.0.0.1:3500` (commit `c2cfd16`, 2026-11-24):

- [x] `GET /health` → `{"status":"ok","engine":"…"}`
- [x] `GET /health/ready` → DB ok
- [x] Log masuk + CAPTCHA (Super Admin); Pengguna Luaran (termasuk **tukar kata laluan pertama** selepas dicipta admin)
- [x] Dashboard: ringkasan inventori / peminjaman / aduan / penyelenggaraan
- [x] Inventori: CRUD ringkas + eksport CSV
- [x] Peminjaman: **tempahan → lulus → serah → pulang**; pinjam segera (`segera`); jejak tindakan
- [x] Aduan: pegawai urus status; awam hantar + edit sendiri semasa `BARU`; awam **tidak** boleh tukar status
- [x] Dokumen: pegawai CRUD; awam baca **AWAM+AKTIF** sahaja (tiada tulis / tiada DALAMAN)
- [x] Carian global `/cari` merentas modul
- [x] Laporan: CRUD + eksport CSV
- [x] Audit ringkas 24j + eksport CSV
- [x] Mail logs API + eksport CSV
- [x] Pengguna luaran **tidak** boleh Inventori/Laporan API; **boleh** peminjaman sendiri + aduan/dokumen awam (selepas clear `require_password_change`)
- [x] Pegawai login → `/dashboard` (bukan `/admin`); Super Admin → `/admin/dashboard`

### Smoke tambahan (Fasa A — Unreleased / harden)

- [ ] Portal CMS: tetapan + halaman `/halaman/:slug` (Super Admin)
- [ ] Inbox notifikasi: unread count + mark-read; SSE loceng sync semula
- [x] Module Registry: `/registry/:kod` + CRUD API jika modul dijana (bukan skema aset)
- [ ] `/docs-api` + `/api/openapi.json` — Super Admin OK; PEGAWAI/awam 403
- [ ] `/admin/integrasi` — Super Admin; webhook secret tidak dipulangkan mentah
- [ ] Aduan/dokumen: tolak `javascript:` / URL bukan https (prod)

### Smoke Fasa D — Wizard Modul

- [x] `/admin/module-wizard` — Super Admin: pratonton SQL + cipta modul (ujian registry)
- [x] Modul baharu muncul di sidebar; UI `/registry/{kod}` CRUD berfungsi (API ujian)
- [ ] PEGAWAI dengan `{kod}.lihat` sahaja: baca OK, tulis 403
- [x] Kod terpelihara (`admin`, `auth`, …) ditolak

### Smoke Fasa E — medan + workflow

- [x] Wizard: medan textarea/url/lookup + workflow enable
- [x] Create tanpa status → `workflow.initial`
- [x] Patch status luar transisi → 400; dalam transisi → OK
- [x] URL `javascript:` ditolak pada medan url

### Smoke Fasa F — geo lookup + cetak + checklist

- [x] Wizard: lookup `bandar|negeri_kod`; create pulangkan `checklist.ok`
- [x] CRUD: bandar mesti sepadan negeri; `/registry/{kod}/cetak` boleh dicetak
- [x] `GET /api/admin/module-wizard/{kod}/checklist` hijau

### Smoke Fasa G — cascade penuh + CSV + surat

- [x] Wizard: `daerah|bandar_kod`, `mukim|daerah_kod`
- [x] `GET /api/registry/{kod}/export.csv` muat turun CSV
- [x] `/registry/{kod}/surat/{id}` cetak surat ringkas

### Smoke Fasa H — letterhead + preset + PDF

- [x] `/admin/letterhead` — simpan org/jabatan/alamat/prefix
- [x] Surat rekod papar letterhead + No. Fail `PREFIX/MODUL/TAHUN/…`
- [x] `/registry/{kod}/surat/{id}?print=1` auto dialog Cetak/PDF
- [x] Wizard: 3 preset; **Cipta terus** dari Permohonan berjaya

### Smoke Fasa J — release 0.3.0

- [x] samara_core / samara versi `0.3.0`; tag `v0.3.0`
- [x] Ujian registry Fasa G/H/I + `--lib` hijau pada DB `samara_test_*`
- [ ] CI GitHub Actions hijau pada tag (jika digunakan)
- [x] Smoke HTTPS staging (`SESSION_SECURE`, HSTS, cookie Secure) — lokal `:3443` + `https://samara.trugate.net` PASS

### Smoke Fasa K — Gov Gate

- [ ] Wizard: SoD + klasifikasi + retensi; `{kod}.lulus` diberi manual kepada pelulus
- [ ] Penulis tanpa `.lulus` → 403 pada status kelulusan; `.urus` tidak cukup
- [ ] Pegawai A (ada `.lulus`) lulus sendiri → 400 SoD
- [ ] Pegawai B lulus → OK; surat papar Klasifikasi / Tempoh simpan
- [ ] Ikut checklist `docs/UAT_GOV.md`

### Smoke Fasa L — Gov Readiness ops

- [ ] `allow_delete=false` → DELETE registry 403; butang Padam tersembunyi
- [ ] Audit CSV: penapis `from`/`to` + lajur `id`; eksport SIU OK
- [ ] Skip-link pada `/admin/pengguna`, `/admin/audit`, `/admin/modules`
- [x] Drill backup→restore + putar rahsia (lihat `DEPLOY.md`) — drill lokal OK; putar rahsia = jadual ops
- [x] Smoke HTTPS (di bawah) ditandakan untuk staging — lokal + `samara.trugate.net` PASS

### Smoke Fasa M — bilingual + e-surat hash

- [ ] BM/EN: login + chrome registry/wizard/audit/pengguna
- [ ] Skip-link: letterhead, dashboard, emel, MFA, lookup
- [ ] Surat papar Kod sah; verify `?sig=` → valid true/false

### Smoke Fasa N — skop jabatan

- [ ] Pegawai Unit A tidak nampak / tidak boleh ubah rekod Unit B (404)
- [ ] Tiada jabatan → hanya rekod sendiri; Super nampak semua
- [ ] `GET /api/auth/me` pulangkan `jabatan`

### Smoke Fasa O — OIDC SSO

- [ ] Tanpa `OIDC_*`: `/auth/oidc/start` 404; login tiada butang SSO
- [ ] Dengan IdP staging: start → callback → sesi; audit `via=OIDC`
- [ ] Paut akaun emel sedia ada; emel unverified ditolak
- [ ] `.env.example` + `DEPLOY.md` seksyen SSO Fasa O

### Smoke UI chrome admin

- [ ] Skrin admin baharu guna `{{ADMIN_TOPCHROME}}` + `{{ADMIN_SCRIPTS}}` (lihat `docs/UI_SOP.md`)
- [ ] Letterhead / Wizard / Emel / MFA: ada BM/EN + loceng notifikasi

### Smoke Fasa P — retensi + jabatan UI

- [ ] Senarai registry: lajur Jabatan; Super penapis jabatan
- [ ] Modul ber-retensi: lencana layak lupus; `?lupus=1`
- [ ] Super dry-run + purge `confirm:LUPUS`; Pegawai 403 `/retention`
- [ ] Padam CRUD masih hormati `allow_delete=false`

### Smoke Fasa Q — staging jabatan + skop domain

- [x] `docs/STAGING.md` + `.env.staging.example` + seed `scripts/seed-staging.sql` (kod)
- [x] `GET /api/jabatan` + dropdown `/admin/pengguna` + master `org_jabatan`
- [x] Inventori skop Unit A ≠ Unit B (ujian `domain_modules` + e2e `jabatan-scope`)
- [x] Letterhead override unit + dokumen upload fail (`/api/dokumen/upload`)
- [ ] UAT staging manual ditandatangani (`UAT_GOV.md`) — bukti teknikal lokal: [`evidence/GATE_LOCAL.md`](evidence/GATE_LOCAL.md)
- [x] Aduan Unit A ≠ Unit B (smoke lokal + skrip); peminjaman silang-unit — sahkan pada staging hidup jika perlu
- [x] Skrip bukti: `uat-smoke-local.ps1`, `https-evidence.ps1`, `restore-drill.ps1`, `record-gate-evidence.ps1`
- [x] Drill backup→restore lokal direkod (`samara_drill`, `backups/drill-log.csv`)
- [x] Smoke HTTPS lokal (`:3443`) + jabatan `https://samara.trugate.net` (evidence 2026-12-05)

### Smoke harden lampiran + a11y

- [x] Upload fail palsu (extensi tidak sepadan magic-bytes) ditolak (unit test)
- [x] Soft-delete / ganti fail bersihkan disk
- [x] Skip-link + fokus modal + label for/id + aria-label tindakan

### Smoke Fasa I — label + lampiran + retention

- [x] Wizard: label BM + jenis `file`; header CRUD papar label
- [x] Muat naik lampiran (≤5MB pdf/imej/txt) + pautan muat turun auth
- [x] `/admin/audit` — polisi penahanan automatik simpan + jalankan sekarang
- [x] Preset Aduan ada medan Lampiran

### Smoke Fasa B/C — keselamatan

- [ ] Migrasi `024_user_totp` + `025_mail_mfa_menus` applied (`totp_*` pada `users`; menu `/admin/emel`, `/admin/mfa`)
- [ ] `/admin/emel` — Super Admin: status SMTP (password masked) + ujian hantar
- [ ] `/admin/mfa` — setup/confirm TOTP; login dengan `totp_code` bila aktif
- [ ] Audit purge API tolak tanpa `confirm: "PURGE"`
- [ ] Header `Content-Security-Policy` ada `nonce-…`; `script-src` **tanpa** `'unsafe-inline'`; HTML `<script nonce="…">`
- [ ] Kata laluan baharu: min 12 + kelas aksara

### Smoke HTTPS (staging/prod)

- [x] `ALLOWED_ORIGIN=https://…` + `SESSION_SECURE=true` — lokal + `https://samara.trugate.net`
- [x] `INTEGRATION_SECRET_KEY` ≥32; `CAPTCHA_SECRET` ≥16 — semasa evidence lokal
- [x] Cookie sesi ada flag `Secure`; HSTS `max-age` > 0 — `https-evidence.ps1` PASS
- [x] CSP mengandungi `upgrade-insecure-requests` — PASS (atau nonce)
- [x] Log masuk + CAPTCHA + MFA (jika diaktifkan) melalui HTTPS origin — `samara.trugate.net` (Google Authenticator, 2026-12-05)
- [x] Drill backup→restore staging direkod (lihat `DEPLOY.md`) — lokal `samara_drill`
- [ ] Semak jadual putar rahsia (CAPTCHA / sesi / INTEGRATION / SMTP)

Nota: pengguna yang dicipta admin dilencong ke `/kemaskini-kata-laluan` sehingga kata laluan ditukar — API domain akan nampak HTML 200 jika langkah ini dilangkau.

## 5. Deploy

- [ ] Reverse proxy → app; probe liveness `/health`, readiness `/health/ready`
- [ ] Log / metrik asas tersedia
- [ ] Backup DB dijadualkan (lihat [DEPLOY.md](./DEPLOY.md) § Backup)
- [ ] Rollback: binary lama + DB restore (migrasi maju sahaja; tiada down migration automatik)

## 6. Selepas release

- [ ] Semak log ralat 15–30 min pertama
- [ ] Catat tag/commit dalam changelog operasi dalaman
- [ ] Tutup atau kemas kini isu yang disertakan dalam release



