# Deploy SAMARA

Checklist promote: [RELEASE.md](./RELEASE.md).  
Integrasi app-ke-app (API key + webhook): [INTEGRATION.md](./INTEGRATION.md).  
Kawalan PDPA/ISMS (rujukan): [COMPLIANCE.md](./COMPLIANCE.md).  
OpenAPI UI: `/docs-api` (alias `/api/docs`); JSON `/api/openapi.json` — **Super Admin** sahaja.

## Prinsip

- **Satu app = satu pangkalan data.** Jangan kongsi `DATABASE_URL` antara `apps/samara`, demo, atau app CLI yang berbeza dalam produksi.
- Boot migrasi: `bridge_app_migrations` → enjin (`_sqlx_migrations`) → domain (`_samara_app_migrations`). Bridge wajib supaya versi domain lama tidak kekal dalam jadual enjin.
- Probe: `GET /health` (proses), `GET /health/ready` (DB).

## Contoh susunan

| App | Bind | DB |
|---|---|---|
| produk `samara` | `BIND_ADDR=0.0.0.0:3500` | `samara_prod` |
| `samara_demo` | `DEMO_BIND_ADDR=127.0.0.1:3501` | `samara_demo` (dev sahaja) |
| app lain (CLI) | `{APP}_BIND_ADDR` | DB sendiri |

## Bootstrap

1. Salin `.env.example` → `.env`; tetapkan `DATABASE_URL`, `ALLOWED_ORIGIN`, `SESSION_SECURE=true`, `CAPTCHA_SECRET` (≥16), `INTEGRATION_SECRET_KEY` (≥32), `ADMIN_*`, SMTP jika perlu. Boot akan gagal jika `ALLOWED_ORIGIN` HTTPS tanpa `SESSION_SECURE`.
2. `cargo run -p samara` (atau binary release). Migrasi dijalankan semasa boot.
3. Load balancer / orchestrator: liveness → `/health`, readiness → `/health/ready`.
4. Semak CI hijau pada commit yang di-deploy (`.github/workflows/ci.yml`).

## Docker

```bash
# Bina imej (non-root UID 10001, HEALTHCHECK /health)
docker build -t samara:local .

# Stack Postgres 16 + app (baca `.env`; DB URL diganti ke service `db`)
docker compose up --build
```

- Static: `SAMARA_CORE_STATIC` / `SAMARA_APP_STATIC` (imej set `/app/static/…`).
- Upload berterusan: volume `samara_uploads` → `UPLOAD_DIR`.
- Produksi: tetapkan `SESSION_SECURE=true`, `ALLOWED_ORIGIN=https://…`, rahsia kuat; di belakang reverse proxy → `TRUST_PROXY=true`.
- Alternatif tanpa Docker: binary release + systemd (`Restart=on-failure`, `EnvironmentFile=/etc/samara.env`).

## MFA (TOTP)

- Setup UI: `/admin/mfa`. Login dengan `totp_code` bila sudah aktif.
- `MFA_ENFORCE_ROLES` — senarai peranan wajib daftar TOTP (contoh `SUPER_ADMIN`).
  - Env tiada + `SESSION_SECURE=true` → lalai `SUPER_ADMIN`.
  - Env tiada + dev → tiada paksaan.
  - `MFA_ENFORCE_ROLES=` (kosong) → nyahaktif paksaan.
- Pengguna tersenarai tanpa TOTP dihalakan ke `/admin/mfa` sehingga aktif.

## Modul domain (produk)

| Modul | Pegawai (`PEGAWAI`) | Pengguna luaran | Super Admin |
|---|---|---|---|
| Inventori / Penyelenggaraan / Notis / Laporan / Carian / Dashboard domain | lihat/urus | tiada | `*` (sokongan) |
| Peminjaman | urus penuh | lihat + hantar (sendiri) | `*` |
| Aduan | urus + kelulusan | hantar & lihat sendiri | `*` |
| Dokumen | CRUD semua skop | baca AWAM+AKTIF | `*` |
| `/admin/*` (pengguna, audit, modul, lookup, portal CMS, …) | tiada | tiada | ya |
| API Docs / Integrasi (`/admin/integrasi`) | tiada (menu) | tiada | ya |

Menu domain **tidak** diikat pada `SUPER_ADMIN` — pentadbir nampak semua melalui kebenaran `*`.

### Portal CMS (SUPER_ADMIN)

| Laluan | Fungsi |
|---|---|
| `/admin/portal-settings` | Hero, meta SEO, footer, robots tambahan, pautan sosial |
| `/admin/halaman` | Halaman statik; publish → `/halaman/<slug>` + footer + sitemap |
| `/admin/portal-cards` | Kad laman utama (sedia ada) |
| `/admin/pengumuman` | Banner portal (sedia ada) |
| `/sitemap.xml`, `/robots.txt` | Awam; dijana dari halaman published + tetapan |

## Nota keselamatan

- `TRUST_PROXY=true` hanya di belakang proxy yang dipercayai (supaya `X-Forwarded-For` sah).
- Cookie sesi: nama berasingan per app (`SESSION_COOKIE` / `{app}.sid`).
- Jangan commit `.env` atau rahsia.
- `PEGAWAI` tiada `admin.akses` (migrasi enjin `…19_admin_role_separation`) — login lencong ke `/dashboard`.
- `PENGGUNA_LUARAN`: aduan (sendiri), dokumen AWAM, tempahan aset (sendiri) — sahkan selepas migrasi portal awam.
- CSP (Fasa C): `script-src` guna nonce per-request (tiada `'unsafe-inline'` pada skrip). `style-src` masih `'unsafe-inline'`. HTTPS menambah `upgrade-insecure-requests`.
- Super Admin: `/admin/emel` (SMTP env), `/admin/mfa` (TOTP).

## Backup

Folder `backups/` di root repo diabaikan git. Skrip rasmi:

| OS | Skrip |
|---|---|
| Windows | `.\scripts\backup.ps1` (−Keep 14, −PgBin, −UploadDir) |
| Linux/macOS | `./scripts/backup.sh` (`BACKUP_KEEP`, cron contoh dalam fail) |
| Restore staging | `./scripts/restore.sh backups/samara-….dump` |

```powershell
# Pastikan DATABASE_URL = DB app (bukan samara_test_*).
$env:DATABASE_URL = "postgres://…"
.\scripts\backup.ps1 -Keep 14
```

```bash
export DATABASE_URL=postgres://…
chmod +x scripts/backup.sh scripts/restore.sh
./scripts/backup.sh
# cron harian 02:15 — lihat komen dalam backup.sh
```

Simpan dump **luar** mesin app (NAS/object storage). Rollback release = binary lama + restore DB ke titik sebelum migrasi baharu.

#### RPO / RTO (sasaran jabatan)

| Metrik | Sasaran lalai | Cara capai |
|--------|---------------|------------|
| **RPO** | ≤ 24 jam | Cron `backup.sh` harian + `BACKUP_OFFSITE_REMOTE` (rclone/S3/scp) |
| **RTO** | ≤ 4 jam | Staging siap; `restore-drill.sh` suku tahunan; binary + dump + uploads |

Offsite: tetapkan `BACKUP_OFFSITE_REMOTE` (cth. `s3://bucket/samara` atau `nas:backups/samara`). `BACKUP_REQUIRE_OFFSITE=true` gagalkan job jika upload gagal. Checksum `.sha256` dijana bersama dump.

### Rahsia (hygiene)

- Jangan commit `.env`. Produksi: Docker secrets / systemd `EnvironmentFile` mode 600 / cloud secret manager.
- Corak **`NAME_FILE`**: baca fail dahulu (cth. `CAPTCHA_SECRET_FILE=/run/secrets/captcha`), kemudian env. Contoh compose: `docker-compose.secrets.example.yml`.
- **Mini-PC / staging lokal (hardened):** lihat [`SECRETS_LOCAL.md`](SECRETS_LOCAL.md) + `scripts/setup-local-secrets.ps1` (folder `secrets/` + ACL Windows).
- Boot fail-closed bila `SESSION_SECURE=true` tanpa `CAPTCHA_SECRET` (≥16) atau `INTEGRATION_SECRET_KEY` (≥32); `ADMIN_PASSWORD` <12 ditolak.
- Medan registry `sensitive`: kunci `FIELD_ENCRYPTION_KEY` (≥32) atau fallback `INTEGRATION_SECRET_KEY` / CAPTCHA.
- Log: `LOG_JSON=true` atau `RUST_LOG_FORMAT=json` untuk SIEM.

### Drill backup → restore (staging, suku tahunan)

1. Ambil dump baharu (`pg_dump` custom) + salin folder `UPLOAD_DIR`.
2. Sediakan DB staging kosong (atau clone) — **jangan** drill pada prod.
3. `./scripts/restore-drill.sh backups/samara-….dump` (ukur masa → `backups/drill-log.csv`) atau `restore.sh` manual; salin upload folder.
4. Boot app staging; semak `/health`, `/health/ready`, log masuk Super Admin, 1 modul registry + 1 surat.
5. Rekod tarikh drill, saiz dump, masa restore, dan isu dalam runbook jabatan.

### Putar rahsia (selepas insiden / berkala)

| Rahsia | Tindakan |
|---|---|
| `CAPTCHA_SECRET` | Tukar (≥16); CAPTCHA lama terbatal serta-merta |
| Cookie/sesi (`SESSION_*` / secret app) | Tukar → semua sesi log keluar |
| `INTEGRATION_SECRET_KEY` | Tukar (≥32); **re-encrypt** rahsia webhook (`enc:v1:`) / jana semula |
| `FIELD_ENCRYPTION_KEY` | Tukar (≥32); medan `sensitive` lama perlu re-encrypt / migrasi data |
| SMTP / `ADMIN_*` | Kemaskini env; uji `/admin/emel` (sokong `SMTP_PASS_FILE`) |
| HTTPS | Semak `ALLOWED_ORIGIN=https://…` + `SESSION_SECURE=true` (lihat `RELEASE.md` Smoke HTTPS) |

### Lampiran registry (Fasa I)

- Folder: `UPLOAD_DIR` (lalai `data/uploads/`) — **bukan** dalam git; kekalkan volume berterusan merentas deploy.
- Muat turun hanya melalui API auth (`/api/registry/:kod/fail/:nama`), bukan `ServeDir` awam.
- Backup: sertakan folder upload bersama dump DB (path fail dalam rekod tidak berguna tanpa fail disk).

### Penahanan audit/mail

- Polisi DB: `/admin/audit` → Penahanan automatik (`system_retention`); loop ~6 jam bila diaktifkan.
- Manual: `POST /api/admin/audit/purge` dengan `confirm: "PURGE"` (min 30 hari) kekal tersedia.

### Skop jabatan (Fasa N / Q)

- Medan `users.jabatan` (profil; dropdown dari `org_jabatan`) menapis **registry + modul domain** (inventori, aduan, peminjaman, laporan, notis, penyelenggaraan, dokumen DALAMAN): Super (`*`) nampak semua; unit sama nampak rekod pencipta seunit; **tiada jabatan** → rekod sendiri sahaja.
- Letterhead `org_letterhead.jabatan` ialah teks kop surat — **bukan** skop akses.
- Staging pilot: `docs/STAGING.md`, `scripts/seed-staging.sql`, `.env.staging.example`.

### SSO / OIDC (Fasa O)

- Lalai: log masuk kata laluan + CAPTCHA. SSO **opt-in** — aktif hanya jika keempat-empat env wajib diisi.
- Env: `OIDC_ISSUER`, `OIDC_CLIENT_ID`, `OIDC_CLIENT_SECRET`, `OIDC_REDIRECT_URI` (contoh `https://host/auth/oidc/callback`); pilihan `OIDC_SCOPES` (lalai `openid profile email`).
- Aliran: Authorization Code + PKCE + state/nonce → paut/cipta `users.oidc_sub` → sesi SAMARA biasa.
- Emel IdP wajib; jika `email_verified=false` ditolak. Akaun sedia ada dipaut bila emel sepadan dan `oidc_sub` masih kosong.
- Butang SSO pada `/login` muncul hanya bila OIDC aktif. Laluan `/auth/oidc/start` & `/auth/oidc/callback` (rate-limit login).
- UAT staging dengan IdP sebenar sebelum produksi; jangan campur sebahagian env (boot gagal).
- Logout IdP: RP-initiated jika discovery ada `end_session_endpoint`. Sesi simpan ID token;
  `POST /api/auth/logout` pulangkan URL IdP (`id_token_hint` + `client_id` + `post_logout_redirect_uri`).
- Env pilihan: `OIDC_POST_LOGOUT_REDIRECT_URI` (lalai `ALLOWED_ORIGIN/`).

### Metrik

- `GET /api/admin/metrics` — Prometheus text (Admin).
- `GET /metrics` — sama, hanya jika `METRICS_PUBLIC=true` (scrape dalaman; jangan dedahkan awam).
- Kaunter: HTTP (aproks.), login ok/fail, OIDC login. Log struktur: `LOG_JSON=true`.

### Dual-control (tindakan merosakkan)

- `DUAL_CONTROL` — jika tiada, ikut `SESSION_SECURE`. Dev: `DUAL_CONTROL=false`.
- UI: `/admin/dual-control` (senarai / lulus / tolak).
- `POST /api/admin/audit/purge` + `confirm:"PURGE"` → `pending_dual` (bukan padam terus).
- `POST /api/admin/retention/run` → dual jika aktif (gelung auto 6 jam kekal terus).
- `POST /api/registry/:kod/retention` + `confirm:"LUPUS"` → sama (dry_run kekal terus).
- Super **lain**: `POST /api/admin/dual-control/:id/approve` atau `/reject`.
- Senarai: `GET /api/admin/dual-control` (`?status=all` untuk sejarah). TTL 24 jam.

### Insiden / PDPA

- UI + API: `/admin/insiden`, `docs/INCIDENT_RESPONSE.md` (sasaran 72 jam PDP — prosedur jabatan).

### E2E / a11y

- Folder `e2e/` (Playwright + axe). Lihat `e2e/README.md`.

### Retensi rekod registry (Fasa P)

- `governance.retention_years` → penapis/lencana **layak lupus**; Super: `GET|POST /api/registry/:kod/retention` (dry-run atau `confirm:"LUPUS"` soft-delete).
- Padam biasa masih hormati `allow_delete`; lupus retensi ialah tindakan Super selepas tempoh.
- Penapis `?jabatan=` (Super) pada list/CSV.
