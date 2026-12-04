# Project SAMARA

Enjin web **Rust / Axum / PostgreSQL** untuk aplikasi kerajaan & agensi: autentikasi, RBAC multi-peranan, portal awam, dan modul domain yang boleh diguna semula.

Produk semasa (`apps/samara`) merangkumi inventori aset, peminjaman, aduan, dokumen, laporan, carian, dan integrasi API.

[![CI](https://github.com/onekay70/project_samara/actions/workflows/ci.yml/badge.svg)](https://github.com/onekay70/project_samara/actions/workflows/ci.yml)

## Ciri utama

| Lapisan | Apa yang ada |
|---|---|
| **Enjin** (`samara_core`) | Login/daftar, CAPTCHA, sesi DB, MFA/OIDC, RBAC, menu bertingkat, audit, dual-control, mailer, Module Registry, letterhead, lookup, SSE, metrics |
| **Produk** (`apps/samara`) | Dashboard, inventori, peminjaman, aduan, dokumen (upload fail), notis, penyelenggaraan, laporan, carian; skop jabatan unit |
| **Portal awam** | `/daftar` + `/login` → `/portal/dashboard`; tempahan aset & aduan (rekod sendiri); dokumen AWAM |
| **Gov / staging** | SoD + retensi + klasifikasi; UAT [`docs/UAT_GOV.md`](docs/UAT_GOV.md); staging [`docs/STAGING.md`](docs/STAGING.md); compliance [`docs/COMPLIANCE.md`](docs/COMPLIANCE.md) |
| **Integrasi** | OpenAPI/Swagger, API key, webhook keluar — lihat [docs/INTEGRATION.md](docs/INTEGRATION.md) |
| **CLI** (`samara_cli`) | Scaffold app baharu & modul domain |

**Multi-peranan:** 1 pengguna boleh ada banyak role (`user_roles`). Kebenaran digabung; `role` paparan = tahap tertinggi.

## Struktur workspace

```text
project_samara/
├── crates/
│   ├── samara_core/     # enjin asas
│   └── samara_cli/      # `samara new` / `module add`
├── apps/
│   ├── samara/          # produk (lalai)
│   └── demo/            # contoh nipis
├── _templates/          # kit modul domain
└── docs/                # deploy, release, integrasi
```

Prinsip: **1 app = 1 pangkalan data.** Jangan kongsi `DATABASE_URL` antara produk, demo, atau app CLI dalam produksi.

## Keperluan

- Rust (edition 2021) + Cargo
- PostgreSQL 14+
- (Opsional) SMTP untuk emel kata laluan / notis

## Quick start

```bash
# 1. Klon & sediakan env
cp .env.example .env
# Edit DATABASE_URL dan ADMIN_EMEL
# (Opsional) tetapkan ADMIN_PASSWORD; jika kosong, kata laluan rawak dijana
# dan dipaparkan sekali pada log semasa boot pertama.
# Untuk HTTPS/produksi, tetapkan CAPTCHA_SECRET rawak sekurang-kurangnya 16 aksara.

# 2. Pastikan Postgres hidup, cipta DB (cth. samara_db)

# 3. Jalankan produk
cargo run -p samara
# → http://127.0.0.1:3500

# Atau Docker (Postgres + app) — lihat docs/DEPLOY.md
# docker compose up --build
```

| URL | Keterangan |
|---|---|
| `/` | Portal rasmi (awam) |
| `/daftar` | Pendaftaran pengguna luaran |
| `/login` | Log masuk (semua peranan) |
| `/portal/dashboard` | Dashboard pengguna awam |
| `/admin/dashboard` | Dashboard admin (perlu `admin.akses`) |
| `/docs-api` | OpenAPI / Swagger (staf) |
| `/health` · `/health/ready` | Liveness / readiness |

Seed Super Admin daripada `.env` (`ADMIN_EMEL` dan `ADMIN_PASSWORD`, jika ditetapkan)
pada boot pertama. Webhook hanya menghantar ke alamat IP awam melalui HTTPS;
HTTP loopback dibenarkan untuk ujian setempat sahaja apabila HTTPS tidak diaktifkan.

### Demo nipis

```bash
cargo run -p samara_demo
# → http://127.0.0.1:3501  (DEMO_BIND_ADDR; guna DB berasingan)
```

### Ujian

```bash
cargo test -p samara_core
cargo test -p samara --test domain_modules

# E2E (app mesti hidup; lihat e2e/README.md)
cd e2e && npm test
```

CI: `.github/workflows/ci.yml` (check + e2e Playwright).

## Peranan & modul (produk)

| Peranan | Fokus |
|---|---|
| `SUPER_ADMIN` | Pentadbiran sistem (`/admin/*`, API Docs) + sokongan penuh (`*`) |
| `PEGAWAI` | Operasi domain sahaja (inventori, peminjaman, aduan urus, …) — tiada `admin.akses` |
| `PENGGUNA_LUARAN` | Portal: tempahan aset (sendiri), aduan (sendiri), dokumen AWAM |

Butiran kebenaran & deploy: [docs/DEPLOY.md](docs/DEPLOY.md).  
Checklist promote: [docs/RELEASE.md](docs/RELEASE.md).

## App / modul baharu

```bash
# Sistem baharu
cargo run -p samara_cli -- new nama_sistem --module pesakit --port 3520

# Modul dalam app sedia ada
cargo run -p samara_cli -- module add nama_modul --app samara
```

Panduan enjin & corak merge: [crates/samara_core/README.md](crates/samara_core/README.md).

## Dokumentasi

| Fail | Isi |
|---|---|
| [CHANGELOG.md](CHANGELOG.md) | Sejarah perubahan produk & enjin |
| [docs/DEPLOY.md](docs/DEPLOY.md) | Bootstrap, env, keselamatan |
| [docs/RELEASE.md](docs/RELEASE.md) | Checklist release + smoke |
| [docs/UAT_STAGING_RUN.md](docs/UAT_STAGING_RUN.md) | Runbook sesi UAT staging (ticklist) |
| [docs/EVIDENCE_PACK.md](docs/EVIDENCE_PACK.md) / [evidence/GATE_LOCAL.md](docs/evidence/GATE_LOCAL.md) | UAT + HTTPS/DR → Gov ≥80% |
| [docs/UAT_GOV.md](docs/UAT_GOV.md) / [STAGING.md](docs/STAGING.md) | Senario gov + boot staging |
| [docs/COMPLIANCE.md](docs/COMPLIANCE.md) | Matriks PDPA/ISMS + residual risk |
| [docs/INTEGRATION.md](docs/INTEGRATION.md) | API key, webhook, OpenAPI |
| [e2e/README.md](e2e/README.md) | Playwright smoke / jabatan / SoD |
| [crates/samara_core/CHANGELOG.md](crates/samara_core/CHANGELOG.md) | Changelog enjin semver |

## Lesen & status

Kod workspace dalam pembangunan aktif (`samara` / `samara_core` **0.3.x**; post-`0.3.0` dalam `[Unreleased]` — Fasa K–Q + maturity).  
Jangan commit `.env` atau rahsia.
