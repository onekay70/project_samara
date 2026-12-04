# SAMARA e2e (Playwright)

Smoke + a11y (axe) untuk halaman awam.

```bash
# Terminal 1 — app hidup (contoh)
cargo run -p samara

# Terminal 2
cd e2e
npm ci
npx playwright install chromium
npm test
```

Env: `E2E_BASE_URL` (lalai `http://127.0.0.1:3500`).

CI: job `e2e` dalam `.github/workflows/ci.yml` (jalan selepas check jika diaktifkan).
