# Staging jabatan — SAMARA (Fasa Q)

Panduan boot staging untuk pilot unit/jabatan. Bukan produksi.

## Profil env

Salin `.env.example` → `.env.staging` (jangan commit):

| Var | Staging |
|-----|---------|
| `DATABASE_URL` | DB staging berasingan |
| `ALLOWED_ORIGIN` | `https://staging.…` |
| `SESSION_SECURE` | `true` (HTTPS) |
| `CAPTCHA_SECRET` / `*_FILE` | ≥16 |
| `INTEGRATION_SECRET_KEY` | ≥32 |
| `ADMIN_PASSWORD` | kukuh ≥12 |
| `DUAL_CONTROL` | `true` (atau ikut SESSION_SECURE) |
| `LOG_JSON` | `true` |
| `BACKUP_OFFSITE_REMOTE` | NAS/S3 staging |

Compose secrets: `docker-compose.secrets.example.yml`.

## Boot ringkas

```bash
# Migrasi enjin + domain berlaku pada boot apps/samara
cargo run -p samara
# atau: docker compose up --build
psql "$DATABASE_URL" -f scripts/seed-staging.sql
```

## Akaun UAT (disyorkan)

| Emel | Peranan | Jabatan |
|------|---------|---------|
| `admin@…` | SUPER_ADMIN | Unit Teknologi Maklumat |
| `pegawai.a@…` | PEGAWAI | Unit A |
| `pegawai.b@…` | PEGAWAI | Unit B |
| `awam@…` | PENGGUNA_LUARAN | — |

Cipta melalui `/admin/pengguna` (dropdown jabatan dari `org_jabatan`).

## Smoke order

1. `/health` + `/health/ready`
2. Login Super + MFA (jika enforce)
3. `/admin/letterhead`, `/admin/emel`, `/admin/dual-control`, `/admin/insiden`
4. Registry: skop Unit A vs B (UAT_GOV senario 6)
5. Domain: inventori / aduan / peminjaman — Unit A tidak nampak ciptaan Unit B (senario 9)
6. Letterhead override unit + dokumen muat naik fail; e2e `jabatan-scope.spec.ts` jika env pegawai A/B diset
6. Backup: `scripts/backup.*` + optional offsite; drill `restore-drill.sh` pada salinan staging

## Skop jabatan (Fasa Q)

- Super (`*`): semua rekod.
- Pegawai dengan jabatan: rekod pencipta **seunit** (modul domain + registry).
- Tiada jabatan: rekod **sendiri** sahaja.
- Dokumen AWAM+AKTIF kekal dibaca merentas unit; DALAMAN ikut skop.
- Master: `GET /api/jabatan`, urus Super `GET|POST /api/admin/jabatan`.

## Runbook sesi

Urutan ticklist masa nyata: [`docs/UAT_STAGING_RUN.md`](UAT_STAGING_RUN.md) (smoke 30–60 min → senario penuh → HTTPS/DR).

Smoke API lokal pantas (selepas boot): `powershell -ExecutionPolicy Bypass -File scripts/uat-smoke-local.ps1`

## Selepas UAT

Isi tandatangan dalam `docs/UAT_GOV.md` dan semak `docs/RELEASE.md` Fasa Q.
