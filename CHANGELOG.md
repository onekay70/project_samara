# Changelog

Semua perubahan penting pada **Project SAMARA** (produk + workspace) dicatat di sini.

Format: [Keep a Changelog](https://keepachangelog.com/).  
Versi enjin terperinci: [crates/samara_core/CHANGELOG.md](crates/samara_core/CHANGELOG.md).

## [Unreleased]

### Ditambah
- **Evidence pack UAT/HTTPS/DR** — `docs/EVIDENCE_PACK.md`, runbook `UAT_STAGING_RUN.md`, skrip `uat-smoke-local.ps1` / `https-evidence.ps1` / `restore-drill.ps1` / `record-gate-evidence.ps1` / proxy HTTPS lokal; gate lokal [`docs/evidence/GATE_LOCAL.md`](docs/evidence/GATE_LOCAL.md) (Gov teknikal ≥80%).
- **Dokumen download skop jabatan** — fail DALAMAN yang dikait tidak boleh dimuat turun unit lain (tutup bypass “orphan” untuk rekod luar skop).
- **Fasa Q (baki)** — letterhead override per unit (`org_letterhead_unit`); dokumen muat naik fail sebenar (`/api/dokumen/upload` + `/fail/:nama`); e2e Playwright skop Unit A vs B (+ seed auto) & smoke SoD preset.
- **Maturity residual / Fasa Q** — rahsia `*_FILE` / Docker secrets; backup offsite + `restore-drill`; UI dual-control + daftar insiden; `FieldSpec.sensitive` AES-GCM; skop jabatan pada modul domain; `docs/STAGING.md` + seed staging.
- **Maturity P2** — dual-control purge/lupus; Playwright smoke + axe a11y (CI e2e).
- **Maturity P0/P1** — glass SOP UI bersama; Docker Compose; MFA enforce roles; OIDC logout; `/metrics`; CSP nonce.
- **Fasa P** — retensi rekod (`layak_lupus`, penapis, dry-run/lupus Super); lajur + penapis jabatan pada registry.
- **Fasa O** — OIDC SSO opt-in (PKCE + state/nonce); `users.oidc_sub`; `/auth/oidc/start|callback`; butang SSO pada login.
- **Fasa N** — skop registry ikut `users.jabatan`; SSO/OIDC readiness (docs + env stubs).
- **Fasa M** — bilingual lite (chrome rasmi), e-surat Kod sah (HMAC) + verify API, skip-link baki admin.
- **Fasa L (Gov Readiness)** — `governance.allow_delete`; audit CSV `from`/`to` + `id`; runbook backup/restore & putar rahsia; skip-link admin.
- **Fasa K (Gov Gate)** — `governance` (SoD, klasifikasi, retensi, `{kod}.lulus`); surat papar klasifikasi/retensi; SOP UAT [`docs/UAT_GOV.md`](docs/UAT_GOV.md).
- **Module Registry + JSON scaffolder** — jadual `module_registry.fields`; `samara-cli scaffold from-json`; shared CRUD `/api/registry/:kod`; UI `/registry/:kod`; pecahan OpenAPI digabung ke Swagger.
- **Inbox notifikasi persisted** — jadual `notifications` + `notification_recipients`; API senarai/unread/mark-read; SSE sebagai wakeup; UI loceng sync semula dari API.

### Keselamatan (Fasa A)
- OpenAPI/Swagger + API admin integrasi: **Super Admin** sahaja.
- Boot guard: HTTPS `ALLOWED_ORIGIN` wajib `SESSION_SECURE`; produksi wajib `INTEGRATION_SECRET_KEY`.
- URL lampiran aduan/dokumen: tolak skema berbahaya; https (http loopback hanya dev).
- Rahsia webhook dienykripsi at rest (`enc:v1:`); senarai API tidak memulangkan secret.
- **Portal CMS (admin):** tetapan portal (hero/SEO/footer), pautan sosial, halaman CMS `/halaman/:slug`, `sitemap.xml` + `robots.txt`.
- Halaman admin **Integrasi** (`/admin/integrasi`) untuk klien API key & webhook.
- Menu kumpulan **Portal CMS** (SUPER_ADMIN): Tetapan, Kad, Halaman, Pengumuman.
- `README.md` dan `CHANGELOG.md` di root untuk paparan GitHub.

### Ditangguh
- Media library / video-audio CMS, RSS, layout drag-drop (fasa kemudian).
- Vault/KMS pusat (rahsia kekal env/`*_FILE`; putar manual) — lihat residual [`docs/COMPLIANCE.md`](docs/COMPLIANCE.md).

### Diubah
- **Pemisahan peranan admin vs operasi:** menu domain (aset, operasi, laporan, dashboard pegawai) diikat pada `PEGAWAI` / `PENGGUNA_LUARAN` sahaja; `/admin/*` + API Docs untuk `SUPER_ADMIN`.
- `PEGAWAI` tiada lagi `admin.akses` / kebenaran enjin admin; login lencong ke `/dashboard`.
- SUPER_ADMIN kekal nampak semua menu melalui kebenaran `*`.
- Buang sisa kebenaran/modul demo (`dewan`, `hello`) dari produk.
- CLI / demo: modul baharu lalai `PEGAWAI` (bukan SUPER_ADMIN).

## [0.3.0] — 2026-12-04

Kilang modul registry (Fasa D–I) + harden B/C. Butiran enjin: [crates/samara_core/CHANGELOG.md](crates/samara_core/CHANGELOG.md). Produk domain + portal awam kekal pada app `samara` **0.3.0**.

## [0.2.0] — 2026-11-24

### Ditambah
- **Portal awam** — dashboard `/portal/dashboard` dengan kaunter aduan/tempahan/dokumen; CTA ke modul.
- **Peminjaman untuk pengguna luaran** — `peminjaman.lihat` + `peminjaman.hantar`; skop rekod sendiri; batal semasa `TEMPAHAN`.
- **Menu sidebar bertingkat** — kumpulan Utama / Aset / Operasi / Laporan / Sistem (+ Portal Saya untuk awam).
- **OpenAPI / Swagger** — `/api/openapi.json`, UI `/docs-api` (aset lokal, patuh CSP).
- **Integrasi app-ke-app** — klien API key, skop, webhook keluar (`aduan.*`, `peminjaman.*`); [docs/INTEGRATION.md](docs/INTEGRATION.md).
- **Aliran peminjaman mendalam** — TEMPAHAN → DILULUSKAN → DIPINJAM → DIPULANGKAN (+ tolak/batal); pinjam segera; jejak `peminjaman_tindakan`; amaran lewat (SSE).
- **Aduan mendalam** — lampiran URL, jejak tindakan, SSE; awam edit/batal hanya semasa `BARU`.
- Modul domain: inventori, peminjaman, aduan, dokumen, notis, penyelenggaraan, laporan, carian global, dashboard staf.
- `samara_cli` — `new` (scaffold app) dan `module add`.
- Kit `_templates/modul_domain` + migrasi domain (`_samara_app_migrations`) dengan bridge dari enjin.
- Dokumentasi deploy/release/smoke: [docs/DEPLOY.md](docs/DEPLOY.md), [docs/RELEASE.md](docs/RELEASE.md).
- CI GitHub Actions (check & test).

### Diubah
- Harden aliran awam (Aduan/Dokumen) dan semakan kebenaran domain.
- Shell admin/portal diseragamkan (topbar, sidebar, notifikasi).

### Keselamatan
- CAPTCHA, rate limit, kunci akaun, `session_version`, Origin/CSRF, CSP, Argon2id.
- Pengguna baharu (admin/daftar) wajib tukar kata laluan sebelum API domain.

## [0.1.0] — 2026-03

### Ditambah
- Workspace enjin `samara_core` + app demo.
- Auth, sesi Postgres, RBAC multi-peranan (`user_roles`), menu sistem, portal, audit, mailer, lookup.
- Pendaftaran awam dengan peranan lalai (`is_default`).
