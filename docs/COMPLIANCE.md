# Matriks kawalan — SAMARA × PDPA / ISMS (rujukan kejuruteraan)

Dokumen ini **bukan** sijil compliance rasmi. Ia memetakan kawalan teknikal sedia ada
kepada soalan audit tipikal sektor awam Malaysia (PDPA 2010, amalan ISMS / kawalan akses).
Guna sebagai lampiran UAT / pen-test / semakan dalaman.

| Kawalan | PDPA / ISMS (ringkas) | Pelaksanaan SAMARA | Bukti |
|--------|------------------------|--------------------|--------|
| Identiti & autentikasi | Kawalan akses | Sesi DB + Argon2; polisi kata laluan; lockout; CAPTCHA; MFA TOTP; OIDC+PKCE | `handlers/auth.rs`, `services/totp.rs`, `services/oidc.rs` |
| MFA privileged | Akaun berkuasa | `MFA_ENFORCE_ROLES` (lalai `SUPER_ADMIN` bila `SESSION_SECURE`) | `middleware/enforce_pw_change.rs`, DEPLOY |
| RBAC | Need-to-know | Peranan data + kebenaran; menu ditapis; `admin.akses` vs `*` | `services/rbac.rs`, migrasi roles |
| SoD | Segregation of duties | `governance.sod` + `{kod}.lulus` | `module_registry.rs`, UAT_GOV |
| Klasifikasi | Klasifikasi maklumat | TERBUKA/TERHAD/SULIT/RAHSIA — **enforce** baca/tulis + label surat | `assert_classification_access` |
| Enkripsi medan | At-rest medan sensitif | `FieldSpec.sensitive` → AES-GCM `enc:v1:` (`FIELD_ENCRYPTION_KEY`) | `services/crypto.rs`, registry CRUD |
| Audit trail | Akauntabiliti | `audit_trails`, UI/CSV, purge confirm, retention | `services/audit.rs`, `/admin/audit` |
| Retensi | Had simpan | Polisi DB + lupus Super | `services/retention.rs`, Fasa P |
| Enkripsi transit | Keselamatan saluran | TLS reverse-proxy; `SESSION_SECURE` + HSTS | `app.rs`, DEPLOY |
| Enkripsi at-rest (app) | Rahsia sensitif | AES-GCM `enc:v1:` (TOTP/webhook/medan); DB TDE = infra | `INTEGRATION_SECRET_KEY` |
| CSP / XSS | Kawalan aplikasi web | Nonce skrip + style-elem; style-attr inline terhad | `middleware/csp.rs` |
| CSRF | Permintaan silang | Semakan Origin | `middleware/origin_check.rs` |
| Backup / DR | Kesinambungan | Dump + checksum + offsite (`BACKUP_OFFSITE_*`); RPO≤24j / RTO≤4j; drill | `scripts/backup*`, `restore-drill.sh` |
| Logging / monitor | Pengesanan | `tracing` + `LOG_JSON`; `/metrics` / `/api/admin/metrics` | `services/metrics.rs` |
| SSO logout | Penamatan sesi IdP | RP-initiated bila `end_session_endpoint` wujud | `OidcRuntime::build_logout_url` |
| Hak subjek data | PDPA access/correction | Profil pengguna (`/api/auth/profile`); padam akaun = proses admin | UI Profil Saya |
| Notifikasi pelanggaran | PDPA breach | Daftar `/admin/insiden` + runbook 72j PDP | `INCIDENT_RESPONSE.md` |
| Dual-control | Dual custody | Purge / lupus / retention-run: Super A→B; UI `/admin/dual-control` | `dual_control_actions` |
| Rahsia | Kawalan kunci | `NAME_FILE` / Docker secrets | `services/secrets.rs`, compose contoh |
| a11y smoke | Ketercapaian | Playwright + axe pada `/login` + halaman admin (CI e2e) | `e2e/` |

## Sasaran skor (rujukan dalaman)

| Metrik | Kod sahaja | + UAT/HTTPS/DR evidence | + KMS + pen-test |
|--------|------------|-------------------------|------------------|
| Gov readiness | ~60% | **≥80%** (sasaran gate) | ~90–95% |
| Kematangan | ~80% | ~88–92% | **~95–100%** |

**Status 2026-12-05 (lokal):** Gov teknikal **~82–85%** — lihat [`evidence/GATE_LOCAL.md`](evidence/GATE_LOCAL.md).  
Paket: [`EVIDENCE_PACK.md`](EVIDENCE_PACK.md).

## Residual risk (akui)

1. Tiada Vault/KMS pusat — kunci masih fail/env/`*_FILE` (bukan HSM); putar manual. Interim lokal: [`SECRETS_LOCAL.md`](SECRETS_LOCAL.md). **Had utama untuk kematangan ≥95%.**
2. Offsite backup bergantung ops (rclone/AWS/SCP dikonfigur jabatan) — bukan SaaS terurus.
3. E2E SoD/MFA penuh masih nipis — ada smoke jabatan + SoD preset + admin axe; MFA end-to-end & SoD pelulus berasingan masih UAT manual.
4. Enkripsi medan opt-in per `sensitive`; klasifikasi sahaja tidak auto-encrypt semua lajur.
5. OIDC logout bergantung sokongan IdP (`end_session_endpoint`).
6. Pemakluman PDP/subjek = prosedur manusia; SAMARA hanya jejak tarikh (`/admin/insiden`).

## Semakan berkala

- [x] Drill restore (`restore-drill.ps1` / `samara_drill`) direkod — 2026-12-05
- [ ] Putar `CAPTCHA_SECRET` / `INTEGRATION_SECRET_KEY` / `FIELD_ENCRYPTION_KEY` (jadual ops; KMS = Option B)
- [x] Semak senarai Super Admin + MFA aktif — 2026-12-05 (`samara.trugate.net`, Google Authenticator)
- [ ] Eksport audit untuk SIEM (jika diminta)
- [ ] Semak insiden terbuka di `/admin/insiden` (semasa ops)
