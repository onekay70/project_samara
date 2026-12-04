# SAMARA e2e (Playwright)

Smoke + a11y (axe) untuk halaman awam dan chrome admin.

```bash
# Terminal 1 — app hidup (contoh)
# Tetapkan ADMIN_PASSWORD supaya ujian admin boleh log masuk.
set ADMIN_PASSWORD=E2e#Kukuh2026!
cargo run -p samara

# Terminal 2
cd e2e
npm install
npx playwright install chromium
npm test
```

Env:

| Var | Lalai |
|-----|--------|
| `E2E_BASE_URL` | `http://127.0.0.1:3500` |
| `E2E_ADMIN_EMEL` / `ADMIN_EMEL` | `e2e-admin@samara.test` (CI) |
| `E2E_ADMIN_PASSWORD` / `ADMIN_PASSWORD` | wajib untuk ujian admin / jabatan / SoD |
| `E2E_PEGAWAI_A_EMEL` / `E2E_PEGAWAI_B_EMEL` | pilihan; lalai `e2e-unit-a@…` / `e2e-unit-b@…` (auto-provision) |

Ujian:

- `smoke.spec.ts` — portal + login a11y
- `admin-pages.spec.ts` — chrome admin + axe
- `jabatan-scope.spec.ts` — Unit A ≠ Unit B (inventori); seed pegawai melalui Super Admin
- `sod-smoke.spec.ts` — preset permohonan; patch `DILULUSKAN` tanpa `.lulus` → 400/403

CI: job `e2e` dalam `.github/workflows/ci.yml` (jalan semua spec di atas).
