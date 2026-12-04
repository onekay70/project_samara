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
| Audit trail | Akauntabiliti | `audit_trails`, UI/CSV, purge confirm, retention | `services/audit.rs`, `/admin/audit` |
| Retensi | Had simpan | Polisi DB + lupus Super | `services/retention.rs`, Fasa P |
| Enkripsi transit | Keselamatan saluran | TLS reverse-proxy; `SESSION_SECURE` + HSTS | `app.rs`, DEPLOY |
| Enkripsi at-rest (app) | Rahsia sensitif | AES-GCM `enc:v1:` (TOTP/webhook); DB TDE = infra | `INTEGRATION_SECRET_KEY` |
| CSP / XSS | Kawalan aplikasi web | Nonce skrip + style-elem; style-attr inline terhad | `middleware/csp.rs` |
| CSRF | Permintaan silang | Semakan Origin | `middleware/origin_check.rs` |
| Backup / DR | Kesinambungan | Skrip dump + drill suku tahunan (manual) | `scripts/backup.*`, DEPLOY |
| Logging / monitor | Pengesanan | `tracing` + `LOG_JSON`; `/metrics` / `/api/admin/metrics` | `services/metrics.rs` |
| SSO logout | Penamatan sesi IdP | RP-initiated bila `end_session_endpoint` wujud | `OidcRuntime::build_logout_url` |
| Hak subjek data | PDPA access/correction | Profil pengguna (`/api/auth/profile`); padam akaun = proses admin | UI Profil Saya |
| Notifikasi pelanggaran | PDPA breach | **Belum** alur automatik — prosedur jabatan | Residual risk |
| Dual-control | Dual custody | Purge audit + lupus retensi: Super A mohon, Super B lulus | `dual_control_actions`, `DUAL_CONTROL` |
| a11y smoke | Ketercapaian | Playwright + axe pada `/login` (CI e2e) | `e2e/` |

## Residual risk (akui)

1. Tiada Vault/KMS pusat — rahsia masih boleh dalam `.env` / Docker secrets.
2. Backup belum job terurus cloud; RPO/RTO ditentukan ops jabatan.
3. Tiada e2e browser / axe WCAG dalam CI.
4. Klasifikasi = kawalan aplikasi, **bukan** enkripsi medan mengikut kelas.
5. OIDC logout bergantung sokongan IdP (`end_session_endpoint`).

## Semakan berkala

- [ ] Drill restore (DEPLOY) direkod
- [ ] Putar `CAPTCHA_SECRET` / `INTEGRATION_SECRET_KEY`
- [ ] Semak senarai Super Admin + MFA aktif
- [ ] Eksport audit untuk SIEM (jika diminta)
