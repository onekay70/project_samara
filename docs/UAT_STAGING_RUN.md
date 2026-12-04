# Runbook UAT Staging — sesi praktikal (~½–1 hari)

Gabungan [`STAGING.md`](STAGING.md) + [`UAT_GOV.md`](UAT_GOV.md) dalam satu urutan.  
Tandatangan akhir kekal di `UAT_GOV.md`.

## A. Sedia (15–30 min)

- [ ] Salin `.env.staging.example` → `.env.staging` (atau guna `.env` lokal untuk **UAT lokal**, bukan HTTPS)
- [ ] DB berasingan / staging; `DATABASE_URL` betul
- [ ] Staging HTTPS: `ALLOWED_ORIGIN=https://…`, `SESSION_SECURE=true`, `DUAL_CONTROL=true`
- [ ] UAT lokal (dev): `SESSION_SECURE=false`, `ALLOWED_ORIGIN=http://127.0.0.1:3500` OK
- [ ] Boot: `cargo run -p samara` (atau Compose) — log migrasi OK
- [ ] `curl /health` dan `/health/ready` → 200
- [ ] `psql "$DATABASE_URL" -f scripts/seed-staging.sql`
- [ ] Cipta akaun di `/admin/pengguna`:

| Akaun | Peranan | Jabatan |
|-------|---------|---------|
| Super | `SUPER_ADMIN` | Unit Teknologi Maklumat (pilihan) |
| Pegawai A | `PEGAWAI` | **Unit A** |
| Pegawai B | `PEGAWAI` | **Unit B** |
| Awam | `PENGGUNA_LUARAN` | — |

## B. Smoke pantas (30–60 min) — wajib sebelum promote

| # | Langkah | Lulus jika | Lokal |
|---|---------|------------|-------|
| 1 | Login Super (+ MFA jika enforce) | Dashboard admin + sidebar | [x] skrip |
| 2 | `/admin/letterhead` — simpan lalai + override **Unit A** | Simpan OK; senarai override nampak | [x] skrip |
| 3 | Pegawai A vs B: cipta aset inventori berbeza | A tidak nampak aset B (total 0); Super nampak kedua | [x] skrip |
| 4 | Aduan: A cipta, B cari tajuk A | B tidak nampak (skop) | [x] skrip |
| 5 | Dokumen: muat naik PDF + skop AWAM+AKTIF | Upload + download 200 | [x] skrip |
| 6 | Dokumen DALAMAN Unit A | Unit B tidak akses fail | [x] skrip (+ fix skop download) |
| 7 | `/admin/dual-control` + `/admin/insiden` | Halaman + API OK | [x] skrip |
| 8 | Surat registry 1 rekod Unit A | Kop/prefix ikut override unit (jika diset) | [x] prefix API |

**Automatik (pilihan, selari):**

```bash
cargo test -p samara --test domain_modules jabatan_scope
cargo test -p samara --test domain_modules dokumen_upload

# App hidup; skrip baca ADMIN_* dari .env:
powershell -ExecutionPolicy Bypass -File scripts/uat-smoke-local.ps1

# Playwright (CI / lokal):
cd e2e && npm test -- jabatan-scope sod-smoke
```

Skrip `uat-smoke-local.ps1` menandakan Bahagian B (letterhead unit, skop inventori A≠B, dokumen upload+download).

## C. Senario gov penuh (2–4 jam) — ikut `UAT_GOV.md`

Tandakan selepas siap:

- [ ] Senario 1 — SoD Permohonan (penulis 403 / pelulus OK)
- [ ] Senario 2 — Lampiran magic-bytes + a11y modal
- [ ] Senario 3 — Dual-control purge
- [ ] Senario 4 — `allow_delete` + audit CSV
- [ ] Senario 5 — BM/EN + Kod sah surat
- [ ] Senario 6 — Skop jabatan registry
- [ ] Senario 7 — OIDC (atau **N/A**)
- [ ] Senario 8 — Retensi layak-lupus
- [ ] Senario 9 — Domain + letterhead unit + dokumen (selesai dalam B jika lengkap)

## D. HTTPS + DR (staging sebenar sahaja, 1–2 jam)

Keperluan & skor: [`EVIDENCE_PACK.md`](EVIDENCE_PACK.md).

```powershell
powershell -ExecutionPolicy Bypass -File scripts/https-evidence.ps1 -BaseUrl https://STAGING_ANDA
.\scripts\backup.ps1 -Keep 14
.\scripts\restore-drill.ps1 backups\samara-….dump   # DB salinan!
powershell -ExecutionPolicy Bypass -File scripts/record-gate-evidence.ps1 -HttpsUrl https://STAGING_ANDA
```

- [ ] Cookie `Secure`, HSTS, CSP (`RELEASE.md` Smoke HTTPS) — fail `backups/evidence-https-*.md`
- [ ] `scripts/backup.*` → fail dump wujud
- [ ] `restore-drill.ps1` / `.sh` pada **salinan** DB — `backups/drill-log.csv`
- [ ] Putar rahsia (catat dalam log ops) — suku tahunan OK untuk pilot pertama

## E. Tutup

- [ ] Isi jadual **Terima / Tolak** + tandatangan dalam [`UAT_GOV.md`](UAT_GOV.md)
- [ ] Tick item staging dalam [`RELEASE.md`](RELEASE.md) § Fasa Q / HTTPS
- [ ] Catat commit/tag binary yang di-UAT

### Anggaran masa

| Skop | Masa |
|------|------|
| A + B sahaja (gate minimum) | 45–90 min |
| A + B + C | ½–1 hari |
| + D (HTTPS/DR) | +1–2 jam |
