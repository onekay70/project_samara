# Integrasi app-ke-app — SAMARA

**Prinsip:** 1 app = 1 DB. App lain **tidak** baca Postgres SAMARA terus. Komunikasi melalui HTTP.

## Corak

```
┌─────────────┐     X-Api-Key      ┌──────────────┐
│  App luar   │ ───────────────►   │  SAMARA      │
│  (HRMIS…)   │ ◄─── webhooks ───  │  (DB sendiri)│
└─────────────┘                    └──────────────┘
```

| Arah | Mekanisme | Contoh |
|---|---|---|
| Luar → SAMARA | REST + `X-Api-Key` | Baca inventori, hantar aduan |
| SAMARA → luar | Webhook POST JSON | `aduan.created`, `peminjaman.status_changed` |

RabbitMQ **tidak** diperlukan untuk fasa ini. Tambah broker kemudian jika ada ramai subscriber / retry kompleks.

## OpenAPI / Swagger

- Dalam shell app (topbar + sidebar): `GET /docs-api` — menu **API Docs** (**SUPER_ADMIN** sahaja)
- Spesifikasi JSON: `GET /api/openapi.json` — dilindungi Super Admin (bukan awam)
- Alias: `/api/docs` → redirect ke `/docs-api`
- Aset Swagger lokal: `/app-static/vendor/swagger-ui/` (patuh CSP)
- Fail sumber: `apps/samara/static/openapi.json` (+ pecahan registry digabung semasa serve)

## Setup pantas

1. Log masuk **Super Admin**.
2. Cipta klien (atau guna UI `/admin/integrasi`):

```http
POST /api/admin/integration/clients
Content-Type: application/json

{
  "kod": "HRMIS",
  "nama": "Sistem HRMIS",
  "skop": ["inventori.baca", "aduan.baca", "aduan.tulis"]
}
```

Respons mengandungi `api_key` (**sekali sahaja**). Simpan di vault app luar.

3. (Opsional) daftar webhook:

```http
POST /api/admin/integration/clients/{id}/webhooks
Content-Type: application/json

{
  "url": "https://hrmis.example/hooks/samara",
  "events": ["aduan.created", "aduan.status_changed", "peminjaman.created", "peminjaman.status_changed"],
  "secret": "rahsia-kongsi"
}
```

4. Panggil API:

```http
GET /api/integration/v1/ping
X-Api-Key: smk_…
```

## Skop

| Skop | Kegunaan |
|---|---|
| `inventori.baca` | `GET /api/integration/v1/inventori/aset` |
| `aduan.baca` | `GET /api/integration/v1/aduan` |
| `aduan.tulis` | `POST /api/integration/v1/aduan` |
| `webhook.urus` | rizab (urusan webhook dari klien) |

## Event webhook

Body:

```json
{
  "event": "aduan.status_changed",
  "at": "2026-11-24T10:00:00+00:00",
  "data": { "id": "…", "dari": "BARU", "ke": "SEDANG_DIPROSES" }
}
```

Header: `X-Samara-Event`, dan `X-Samara-Webhook-Secret` jika diset.

Delivery dicatat dalam `integration_webhook_deliveries` (best-effort, timeout ~8s).

## Keselamatan

- Jangan commit `api_key`.
- Produksi: webhook **https://` sahaja (localhost HTTP dibenarkan untuk ujian).
- Putar kunci: padam klien lama + cipta baharu.
- Jangan kongsi `DATABASE_URL` antara app.
