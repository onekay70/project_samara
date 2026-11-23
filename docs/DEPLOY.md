# Deploy SAMARA

Checklist promote: [RELEASE.md](./RELEASE.md).

## Prinsip

- **Satu app = satu pangkalan data.** Jangan kongsi `DATABASE_URL` antara `apps/samara`, demo, atau app CLI yang berbeza dalam produksi.
- Migrasi enjin (`samara_core`) → `_sqlx_migrations`. Migrasi domain app → `_samara_app_migrations` (`run_app_migrations`).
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

## Nota keselamatan

- `TRUST_PROXY=true` hanya di belakang proxy yang dipercayai (supaya `X-Forwarded-For` sah).
- Cookie sesi: nama berasingan per app (`SESSION_COOKIE` / `{app}.sid`).
- Jangan commit `.env` atau rahsia.
