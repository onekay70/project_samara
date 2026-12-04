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
  const pw = process.env.E2E_ADMIN_PASSWORD || process.env.ADMIN_PASSWORD || 'E2e#Kukuh2026!';

  await page.goto('/login');
  const { token, answer } = await solveCaptcha(page);

  await page.locator('input[name="emel"], input#emel, input[type="email"]').first().fill(emel);
  await page
    .locator('input[name="kata_laluan"], input#kata_laluan, input[type="password"]')
    .first()
    .fill(pw);

  const captchaAns = page.locator(
    'input[name="captcha_answer"], input#captcha_answer, input[name="jawapan"]',
  ).first();
  if (await captchaAns.count()) {
    await captchaAns.fill(String(answer));
  }
  // Token biasanya hidden
  await page.evaluate(
    ({ token, answer }) => {
      const t =
        document.querySelector<HTMLInputElement>('input[name="captcha_token"], input#captcha_token');
      if (t) t.value = token;
      const a = document.querySelector<HTMLInputElement>(
        'input[name="captcha_answer"], input#captcha_answer',
      );
      if (a) a.value = String(answer);
    },
    { token, answer },
  );

  // Cuba API login terus (lebih stabil daripada UI form)
  const loginRes = await page.request.post('/api/auth/login', {
    data: {
      emel,
      kata_laluan: pw,
      captcha_token: token,
      captcha_answer: answer,
    },
  });
  if (!loginRes.ok()) {
    const err = await loginRes.text();
    throw new Error(`Login gagal (${loginRes.status()}): ${err}`);
  }

  await page.goto('/admin/dashboard');
  await expect(page.locator('.sidebar, #sidebar').first()).toBeVisible({ timeout: 15_000 });
}
