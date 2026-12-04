# Changelog — samara_core

Format mengikut [Keep a Changelog](https://keepachangelog.com/). Versi semantik: `MAJOR.MINOR.PATCH`.

## [Unreleased]

### Ditambah
- Fasa Q baki: `org_letterhead_unit` + admin override; surat/`/api/letterhead` ikut jabatan pencipta; `save_dokumen_file` + route upload/download dokumen (produk).
- Maturity residual: `services/secrets` (`*_FILE`); backup offsite env + `restore-drill.sh`; dual-control UI; `/admin/insiden`; `FieldSpec.sensitive` → AES-GCM; master `org_jabatan` + skop domain.
- Maturity P2: dual-control pada purge/lupus; Playwright e2e + axe.
- Maturity P0/P1: chrome glass SOP; MFA enforce; OIDC RP-logout; `/metrics`; CSP nonce; Docker Compose.
- Fasa P: `layak_lupus` + `created_by_jabatan` pada list/get/CSV; penapis `?lupus=` / `?jabatan=`; `GET|POST /api/registry/:kod/retention` (Super, confirm `LUPUS`).
- Fasa O: OIDC Authorization Code + PKCE (`openidconnect`); migrasi `oidc_sub`; start/callback; paut/cipta akaun; sesi SAMARA; butang SSO bila env aktif.
- Fasa N: skop rekod registry ikut `users.jabatan` (super bypass; tiada jabatan → sendiri); `jabatan` pada `/api/auth/me`; SSO readiness docs + `OIDC_*` stubs.
- Fasa M: bilingual lite BM/EN (login + chrome registry/wizard/audit/pengguna); e-surat `Kod sah` HMAC + `GET …/surat/:id/verify`; skip-link letterhead/dashboard/emel/MFA/lookup.
- Fasa L (Gov Readiness): `governance.allow_delete` (larang padam); audit list/CSV `from`/`to` + lajur `id`; drill backup/restore + putar rahsia dalam `DEPLOY.md`; skip-link pengguna/audit/modules + focus trap modal pengguna.
- Fasa K (Gov Gate): `governance` (SoD, klasifikasi, retensi); kelulusan ketat `{kod}.lulus` (bukan `.urus`); `.lulus` tidak auto-grant; cipta paksa status awal; surat papar klasifikasi/retensi; `docs/UAT_GOV.md`.
- Harden lampiran: semakan magic-bytes; padam fail disk pada soft-delete / ganti fail.
- A11y asas registry/wizard/surat: skip-link (wizard di awal body), `sr-only`, label `for`/`id`, fokus modal + focus trap / backdrop / pulih opener, `aria-*`, Esc tutup modal.

## [0.3.0] — 2026-12-04

Kilang modul registry + harden operasi untuk pilot jabatan.

### Ditambah
- Fasa I: `FieldSpec.label` + jenis `file` (upload/download auth); penahanan automatik `system_retention` + `/api/admin/retention`; had badan 6 MiB.
- Fasa H: letterhead rasmi (`org_letterhead`, `/admin/letterhead`); nombor fail + mode PDF (`?print=1`) pada surat; preset wizard (Aduan/Permohonan/Inventori) + `create-from-preset`.
- Fasa G: lookup `daerah`/`mukim` (cascade); eksport CSV `/api/registry/:kod/export.csv`; surat rekod `/registry/:kod/surat/:id`.
- Fasa F: lookup hierarki `bandar` + `lookup_parent`; halaman cetak `/registry/:kod/cetak`; checklist post-scaffold pada create + `GET …/checklist`.
- Fasa E: medan registry `textarea` / `url` / `lookup` (negeri); `workflow` status + transisi dalam spek/config; wizard UI + enforce pada create/update.
- Fasa D: Wizard Module Registry (`/admin/module-wizard`) — preview DDL + cipta runtime; RBAC `{kod}.lihat` / `{kod}.urus` (legacy role gate kekal); menu Super Admin.
- Fasa C: middleware CSP nonce per-request; suntik `nonce` ke `<script>` HTML; `script-src` tanpa `'unsafe-inline'` (style masih inline). Docs backup + smoke HTTPS/Fasa B–C dalam `RELEASE.md` / `DEPLOY.md`.
- Fasa B keselamatan: polisi kata laluan (min 12 + kelas aksara), CAPTCHA julat lebih besar + rate-limit, TOTP MFA Super Admin (`/admin/mfa`, login `totp_code`), tetapan/ujian emel env-backed (`/admin/emel`), audit purge `confirm:"PURGE"`, log `FORBIDDEN` Super Admin, CSP `upgrade-insecure-requests` (HTTPS) + helper nonce.
- Module Registry: jadual `module_registry`, spek medan JSON v1, shared CRUD `/api/registry/:kod*`, halaman `/registry/:kod`.
- Inbox notifikasi: `notifications` / `notification_recipients`; `/api/notifications*`; SSE `InboxChanged` wakeup (`AuthUser`).
- `validate_public_url` / `_opt` untuk lampiran https (http loopback hanya dev).
- Portal CMS: `portal_settings`, `portal_social_links`, `cms_pages`; admin pages + public `/halaman/:slug`.
- `GET /sitemap.xml`, `GET /robots.txt`, `GET /api/portal/settings`.
- `validate_slug` untuk slug CMS (tolak reserved paths).

### Diubah
- `POST /api/admin/audit/purge` memerlukan `confirm: "PURGE"`.
- Preset `menu_group` guna kunci kecil (`operasi` / `aset`); had `per_page` senarai registry 200 untuk cetak.

## [0.2.0] — 2026-11-23

### Ditambah
- `run_app_migrations` — tracking migrasi domain pada `_samara_app_migrations` (bridge sekali dari `_sqlx_migrations`).
- `ENGINE_VERSION` — versi crate pada runtime.
- `GET /health` (liveness) dan `GET /health/ready` (DB).
- Kebenaran enjin: `audit.lihat`, `pengguna.urus`, `modul.urus` (+ migrasi seed PEGAWAI).
- `NotificationEvent::DomainAlert` untuk makluman produk (cth. pinjaman lewat).
- Audit/mail: eksport CSV, ringkas 24j, penahanan (`POST /api/admin/audit/purge`), kolum ralat mel.

### Diubah
- `run_migrations` hanya menjalankan migrasi folder enjin (tiada `ignore_missing` untuk domain).

## [0.1.0] — 2026-03

- Enjin asas: auth, sesi, RBAC, menu, mailer, lookup, modul enable/disable, SSE notifikasi.
