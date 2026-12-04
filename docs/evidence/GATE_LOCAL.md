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
| Tandatangan manusia `UAT_GOV.md` | **PASS** | Hazwan · 05/12/2026 |
| Staging jabatan HTTPS sebenar (`https://samara.trugate.net`) | **PASS** | 2026-12-05 — cookie Secure + HSTS `max-age=31536000`; artefak `backups/evidence-https-20261205-014821.md` |
| Login + CAPTCHA + MFA (TOTP) atas HTTPS jabatan | **PASS** | Manual 2026-12-05 — Super Admin + Google Authenticator di `samara.trugate.net` |

## Anggaran skor

Selepas DR + HTTPS jabatan + login/MFA: **Gov readiness ~85–88%** (sasaran ≥80% dicapai).  
Kematangan kekal ~88–92% tanpa KMS / pen-test.

Artefak mentah dalam `backups/` (gitignore) — jangan commit dump/sijil.
