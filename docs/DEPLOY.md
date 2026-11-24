# Deploy SAMARA

Checklist promote: [RELEASE.md](./RELEASE.md).  
Integrasi app-ke-app (API key + webhook): [INTEGRATION.md](./INTEGRATION.md).  
OpenAPI UI: `/api/docs`.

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

1. Salin `.env.example` → `.env`; tetapkan `DATABASE_URL`, `ALLOWED_ORIGIN`, `SESSION_SECURE=true`, `CAPTCHA_SECRET` (≥16), `ADMIN_*`, SMTP jika perlu.
2. `cargo run -p samara` (atau binary release). Migrasi dijalankan semasa boot.
3. Load balancer / orchestrator: liveness → `/health`, readiness → `/health/ready`.
4. Semak CI hijau pada commit yang di-deploy (`.github/workflows/ci.yml`).

## Modul domain (produk)

| Modul | Pegawai | Pengguna luaran |
|---|---|---|
| Inventori / Peminjaman / Laporan / Notis / Penyelenggaraan | lihat/urus | tiada |
| Aduan | urus + kelulusan | hantar & lihat sendiri |
| Dokumen | CRUD semua skop | baca AWAM+AKTIF |
| Dashboard / Carian | ya | carian ikut kebenaran |

## Nota keselamatan

- `TRUST_PROXY=true` hanya di belakang proxy yang dipercayai (supaya `X-Forwarded-For` sah).
- Cookie sesi: nama berasingan per app (`SESSION_COOKIE` / `{app}.sid`).
- Jangan commit `.env` atau rahsia.
- Peranan `PENGGUNA_LUARAN` hanya boleh Aduan (sendiri) + Dokumen awam — sahkan selepas migrasi `…08_modul_baharu`.
