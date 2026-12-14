import { Page, expect } from '@playwright/test';

/** Selesaikan CAPTCHA API (a + b / a − b) seperti ujian Rust. */
export async function solveCaptcha(page: Page): Promise<{ token: string; answer: number }> {
  const res = await page.request.get('/api/auth/captcha');
  expect(res.ok()).toBeTruthy();
  const body = await res.json();
  const token = String(body.token);
  const q = String(body.question || '');
  const nums = (q.match(/\d+/g) || []).map(Number);
  if (nums.length < 2) throw new Error(`CAPTCHA tidak dijangka: ${q}`);
  const answer = /[−\-]/.test(q) ? Math.max(0, nums[0] - nums[1]) : nums[0] + nums[1];
  return { token, answer };
}

export async function loginAsAdmin(page: Page) {
  const emel = process.env.E2E_ADMIN_EMEL || process.env.ADMIN_EMEL || 'e2e-admin@samara.test';
  const pwSeed = process.env.E2E_ADMIN_PASSWORD || process.env.ADMIN_PASSWORD || 'E2e#Kukuh2026!';
  const pwActive = process.env.E2E_ADMIN_PASSWORD_NEXT || 'E2e#Kukuh2026x!';
  // Cuba kata laluan aktif dahulu: worker selari yang mula-mula mungkin
  // sudah tukar kata laluan; elak lockout akibat percubaan seed berulang.
  const candidates = pwSeed === pwActive ? [pwSeed] : [pwActive, pwSeed];

  await page.goto('/login');

  let loginBody: any = null;
  let usedPw = pwSeed;
  let lastErr = '';
  for (const pwTry of candidates) {
    usedPw = pwTry;
    const { token, answer } = await solveCaptcha(page);
    const loginRes = await page.request.post('/api/auth/login', {
      data: {
        emel,
        kata_laluan: pwTry,
        captcha_token: token,
        captcha_answer: answer,
      },
    });
    if (loginRes.ok()) {
      loginBody = await loginRes.json();
      break;
    }
    lastErr = `Login gagal (${loginRes.status()}): ${await loginRes.text()}`;
    if (loginRes.status() === 429) break;
  }
  if (!loginBody) {
    throw new Error(lastErr || 'Login gagal');
  }

  // Seed admin dibuat dengan require_password_change=TRUE: login pertama
  // pulangkan must_change_password dan middleware sekat /admin/* sehingga
  // kata laluan ditukar. Tukar ke kata laluan aktif e2e (idempotent: jika
  // kata laluan lama sudah tidak sah, login dengan pw aktif semula).
  if (loginBody.must_change_password) {
    const ch = await page.request.post('/api/auth/change-password', {
      data: { kata_laluan_lama: usedPw, kata_laluan_baharu: pwActive },
    });
    if (!ch.ok()) {
      throw new Error(`Tukar kata laluan admin gagal (${ch.status()}): ${await ch.text()}`);
    }
  }

  await page.goto('/admin/dashboard');
  await expect(page.locator('.sidebar, #sidebar').first()).toBeVisible({ timeout: 15_000 });
}
