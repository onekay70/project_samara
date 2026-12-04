# Evidence pack — UAT + HTTPS/DR (ke arah Gov ≥80% · Kematangan tinggi)

Paket ini menutup **bukti operasi** yang tinggal selepas kod Fasa K–Q.  
Tanpa bukti bertarikh, gov readiness kekal ~60% walaupun kawalan sudah ada dalam kod.

## Sasaran

| Metrik | Sasaran anda | Cara capai |
|--------|--------------|------------|
| Gov readiness | **≥ 80%** | UAT bertandatangan + smoke HTTPS staging + 1 drill backup/restore direkod |
| Kematangan | **95–100%** | Lihat § “Had kematangan” — 95%+ biasanya perlukan KMS/secret manager + pen-test |

## Keperluan (pra-syarat)

### Wajib untuk Gov ≥80%

| # | Item | Catatan |
|---|------|---------|
| 1 | DB staging **berasingan** (bukan prod, bukan `samara_test_*`) | `DATABASE_URL` unik |
| 2 | App boot pada URL staging | `cargo run` / Compose / VM |
| 3 | Akaun: 1 Super (+ MFA jika enforce), Pegawai A/B (Unit A/B), 1 awam | `/admin/pengguna` |
| 4 | Super **kedua** (untuk dual-control approve) | Atau `DUAL_CONTROL=false` hanya di lokal |
| 5 | Masa ½–1 hari untuk UAT penuh / 45–90 min untuk gate B | [`UAT_STAGING_RUN.md`](UAT_STAGING_RUN.md) |

### Wajib untuk bukti HTTPS

| # | Item | Catatan |
|---|------|---------|
| 1 | URL `https://…` + sijil sah (atau staging internal CA) | Reverse proxy (nginx/Caddy/IIS) → app |
| 2 | Env: `ALLOWED_ORIGIN=https://…`, `SESSION_SECURE=true`, `TRUST_PROXY=true` | Boot gagal jika tak sepadan |
| 3 | `CAPTCHA_SECRET` ≥16, `INTEGRATION_SECRET_KEY` ≥32 | Tetap merentas restart |
| 4 | Akses dari mesin yang boleh `curl` URL staging | Skrip `https-evidence.ps1` |

### Wajib untuk bukti DR

| # | Item | Catatan |
|---|------|---------|
| 1 | `pg_dump` / `pg_restore` dalam PATH (`PGBIN` pada Windows) | PostgreSQL client tools |
| 2 | Folder `backups/` boleh tulis | Sudah di-`.gitignore` |
| 3 | DB **salinan** untuk restore-drill (jangan prod) | `restore-drill.ps1` / `.sh` |
| 4 | (Pilihan) offsite: `BACKUP_OFFSITE_REMOTE` + rclone/AWS | Residual jika tiada |

### Tidak wajib untuk 80% gov (tapi naikkan skor)

- OIDC IdP staging sebenar  
- Vault/KMS  
- Pen-test formal  

## Cara setel (urutan)

### Langkah 1 — Smoke UAT (kod + skop)

```powershell
# App mesti hidup; skrip baca ADMIN_* dari .env
powershell -ExecutionPolicy Bypass -File scripts/uat-smoke-local.ps1
```

Lulus = letterhead unit + inventori A≠B + dokumen upload.  
Kemudian lengkapkan senario C manual dalam [`UAT_GOV.md`](UAT_GOV.md) (SoD, dual-control, dll.) dan **tandatangan**.

### Langkah 2 — Bukti HTTPS

**Lokal (self-signed):** `prep-local-https.ps1` → boot `SESSION_SECURE` + `node scripts/local-https-proxy.mjs` →  
`https-evidence.ps1 -BaseUrl https://127.0.0.1:3443 -SkipCertCheck` (atau `boot-https-local.ps1`).

**Staging jabatan:**

```powershell
powershell -ExecutionPolicy Bypass -File scripts/https-evidence.ps1 -BaseUrl https://staging.contoh.gov.my
# Output → backups/evidence-https-*.md
```

Semak: `Strict-Transport-Security`, cookie `Secure`, CSP ada `upgrade-insecure-requests` / nonce, `/health` 200.

### Langkah 3 — Bukti DR (backup + drill)

```powershell
$env:DATABASE_URL = "postgres://…staging…"   # BUKAN prod
.\scripts\backup.ps1 -Keep 14
.\scripts\restore-drill.ps1 backups\samara-….dump
# Log → backups/drill-log.csv + evidence markdown
```

### Langkah 4 — Rekod gate

```powershell
powershell -ExecutionPolicy Bypass -File scripts/record-gate-evidence.ps1
```

Isi/ tandatangan [`UAT_GOV.md`](UAT_GOV.md); tick [`RELEASE.md`](RELEASE.md) § Fasa Q + Smoke HTTPS.

## Anggaran skor selepas evidence

| Selepas… | Gov (anggaran) | Kematangan (anggaran) |
|----------|----------------|------------------------|
| Kod sahaja (status semasa) | ~60% | ~80% |
| + UAT bertandatangan + smoke B | ~72% | ~84% |
| + HTTPS evidence staging | ~78% | ~88% |
| + DR drill direkod | **~82–85%** | ~90% |
| + OIDC IdP hidup + e2e MFA/SoD tebal | ~88% | ~92% |
| + Vault/KMS atau secret manager jabatan | ~90% | **~95–97%** |
| + Pen-test + SIEM berkala | ~95% | ~98–100% |

## Had kematangan (jujur)

**95–100%** tanpa KMS/secret manager pusat biasanya **tidak realistik** untuk kerangka kerajaan — residual #1 dalam [`COMPLIANCE.md`](COMPLIANCE.md) kekal.  
Cadangan: target **Gov ≥80%** dulu (boleh dengan evidence pack ini); kematangan **~90–92%** tanpa KMS; **≥95%** bila jabatan sediakan Vault/AWS SM/Azure Key Vault + putar rahsia terurus.
