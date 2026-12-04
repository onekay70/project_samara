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
| `E2E_ADMIN_PASSWORD` / `ADMIN_PASSWORD` | wajib untuk `admin-pages.spec.ts` |

CI: job `e2e` dalam `.github/workflows/ci.yml`.
