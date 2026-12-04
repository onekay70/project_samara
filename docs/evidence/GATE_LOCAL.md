# Gate evidence — lokal (Gov ≥80% path)

Tarikh teknikal: **2026-12-05** · Commit kerja berkaitan: lihat `git log` (evidence pack + UAT lanjutan).

## Keputusan

| Bukti | Status | Nota |
|-------|--------|------|
| UAT smoke Bahagian B (`uat-smoke-local.ps1`) | **PASS** | Inventori/aduan A≠B, dokumen AWAM+DALAMAN skop, letterhead unit, dual-control + insiden |
| Fix skop download dokumen DALAMAN | **PASS** | Unit B → 404; ujian `dokumen_dalaman_skop_unit_a_vs_b` |
| Backup `scripts/backup.ps1` | **PASS** | `backups/samara-20261205-010615.dump` (+ sha256, uploads zip) |
| Restore-drill → DB `samara_drill` | **PASS** | `backups/drill-log.csv` + `evidence-drill-*.md` (~1s OK) |
| HTTPS lokal (self-signed + proxy `:3443`) | **PASS** | HSTS, CSP, cookie Secure, health/ready — `backups/evidence-https-*.md` |
| Tandatangan manusia `UAT_GOV.md` | **Pending** | Sila isi nama/tarikh |
| Staging jabatan HTTPS sebenar (bukan 127.0.0.1) | **Pending** | Ulang `https-evidence.ps1` pada URL jabatan |

## Anggaran skor

Selepas DR + HTTPS lokal + UAT smoke B: **Gov readiness ~82–85%** (sasaran ≥80% dicapai untuk gate teknikal).  
Kematangan kekal ~88–92% tanpa KMS.

Artefak mentah dalam `backups/` (gitignore) — jangan commit dump/sijil.
