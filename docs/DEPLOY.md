# Deploy SAMARA

Checklist promote: [RELEASE.md](./RELEASE.md).  
Integrasi app-ke-app (API key + webhook): [INTEGRATION.md](./INTEGRATION.md).  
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

Folder `backups/` di root repo diabaikan git. Contoh dump semasa (Windows / `pg_dump` dalam PATH):

```powershell
# Pastikan DATABASE_URL menunjuk DB app (bukan samara_test_*).
$pgBin = "C:\Program Files\PostgreSQL\17\bin"   # laraskan versi
New-Item -ItemType Directory -Force backups | Out-Null
$stamp = Get-Date -Format "yyyyMMdd-HHmmss"
& "$pgBin\pg_dump.exe" --dbname=$env:DATABASE_URL --format=custom --file="backups/samara-$stamp.dump"
```

Restore (staging sahaja; jangan overwrite prod tanpa pengesahan):

```powershell
& "$pgBin\pg_restore.exe" --clean --if-exists --dbname=$env:DATABASE_URL "backups/samara-YYYYMMDD-HHMMSS.dump"
```

Jadualkan dump harian + simpan luar mesin app. Rollback release = binary lama + restore DB ke titik sebelum migrasi baharu.

### Drill backup → restore (staging, suku tahunan)

1. Ambil dump baharu (`pg_dump` custom) + salin folder `UPLOAD_DIR`.
2. Sediakan DB staging kosong (atau clone) — **jangan** drill pada prod.
3. `pg_restore --clean --if-exists` ke staging; salin upload folder.
4. Boot app staging; semak `/health`, `/health/ready`, log masuk Super Admin, 1 modul registry + 1 surat.
5. Rekod tarikh drill, saiz dump, masa restore, dan isu dalam runbook jabatan.

### Putar rahsia (selepas insiden / berkala)

| Rahsia | Tindakan |
|---|---|
| `CAPTCHA_SECRET` | Tukar (≥16); CAPTCHA lama terbatal serta-merta |
| Cookie/sesi (`SESSION_*` / secret app) | Tukar → semua sesi log keluar |
| `INTEGRATION_SECRET_KEY` | Tukar (≥32); **re-encrypt** rahsia webhook (`enc:v1:`) / jana semula |
| SMTP / `ADMIN_*` | Kemaskini env; uji `/admin/emel` |
| HTTPS | Semak `ALLOWED_ORIGIN=https://…` + `SESSION_SECURE=true` (lihat `RELEASE.md` Smoke HTTPS) |

### Lampiran registry (Fasa I)

- Folder: `UPLOAD_DIR` (lalai `data/uploads/`) — **bukan** dalam git; kekalkan volume berterusan merentas deploy.
- Muat turun hanya melalui API auth (`/api/registry/:kod/fail/:nama`), bukan `ServeDir` awam.
- Backup: sertakan folder upload bersama dump DB (path fail dalam rekod tidak berguna tanpa fail disk).

### Penahanan audit/mail

- Polisi DB: `/admin/audit` → Penahanan automatik (`system_retention`); loop ~6 jam bila diaktifkan.
- Manual: `POST /api/admin/audit/purge` dengan `confirm: "PURGE"` (min 30 hari) kekal tersedia.

### Skop jabatan (Fasa N)

- Medan `users.jabatan` (profil) menapis rekod registry: Super (`*`) nampak semua; unit sama nampak rekod pencipta seunit; **tiada jabatan** → rekod sendiri sahaja.
- Letterhead `org_letterhead.jabatan` ialah teks kop surat — **bukan** skop akses.

### SSO / OIDC (Fasa O)

- Lalai: log masuk kata laluan + CAPTCHA. SSO **opt-in** — aktif hanya jika keempat-empat env wajib diisi.
- Env: `OIDC_ISSUER`, `OIDC_CLIENT_ID`, `OIDC_CLIENT_SECRET`, `OIDC_REDIRECT_URI` (contoh `https://host/auth/oidc/callback`); pilihan `OIDC_SCOPES` (lalai `openid profile email`).
- Aliran: Authorization Code + PKCE + state/nonce → paut/cipta `users.oidc_sub` → sesi SAMARA biasa.
- Emel IdP wajib; jika `email_verified=false` ditolak. Akaun sedia ada dipaut bila emel sepadan dan `oidc_sub` masih kosong.
- Butang SSO pada `/login` muncul hanya bila OIDC aktif. Laluan `/auth/oidc/start` & `/auth/oidc/callback` (rate-limit login).
- UAT staging dengan IdP sebenar sebelum produksi; jangan campur sebahagian env (boot gagal).
- Logout IdP (RP-initiated / end_session) belum disokong — log keluar SAMARA sahaja.

### Retensi rekod registry (Fasa P)

- `governance.retention_years` → penapis/lencana **layak lupus**; Super: `GET|POST /api/registry/:kod/retention` (dry-run atau `confirm:"LUPUS"` soft-delete).
- Padam biasa masih hormati `allow_delete`; lupus retensi ialah tindakan Super selepas tempoh.
- Penapis `?jabatan=` (Super) pada list/CSV.
