import { test, expect, Page } from '@playwright/test';
import { solveCaptcha } from '../helpers/auth';

async function loginAs(page: Page, emel: string, pw: string) {
  const { token, answer } = await solveCaptcha(page);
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
    throw new Error(`Login gagal ${emel} (${loginRes.status()}): ${err}`);
  }
}

test.describe('Skop jabatan Unit A vs B', () => {
  const emelA = process.env.E2E_PEGAWAI_A_EMEL || '';
  const pwA = process.env.E2E_PEGAWAI_A_PASSWORD || process.env.E2E_PEGAWAI_PASSWORD || '';
  const emelB = process.env.E2E_PEGAWAI_B_EMEL || '';
  const pwB = process.env.E2E_PEGAWAI_B_PASSWORD || process.env.E2E_PEGAWAI_PASSWORD || '';

  test.beforeEach(() => {
    test.skip(
      !emelA || !pwA || !emelB || !pwB,
      'E2E_PEGAWAI_A_EMEL / E2E_PEGAWAI_B_EMEL (+ password) diperlukan',
    );
  });

  test('Unit A tidak nampak aset ciptaan Unit B', async ({ browser }) => {
    const ctxA = await browser.newContext();
    const pageA = await ctxA.newPage();
    await loginAs(pageA, emelA, pwA);

    const kodA = `E2E-A-${Date.now().toString(36)}`;
    const createA = await pageA.request.post('/api/inventori/aset', {
      data: { kod: kodA, nama: 'Aset E2E Unit A', status: 'AKTIF' },
    });
    expect(createA.ok(), await createA.text()).toBeTruthy();

    const ctxB = await browser.newContext();
    const pageB = await ctxB.newPage();
    await loginAs(pageB, emelB, pwB);

    const kodB = `E2E-B-${Date.now().toString(36)}`;
    const createB = await pageB.request.post('/api/inventori/aset', {
      data: { kod: kodB, nama: 'Aset E2E Unit B', status: 'AKTIF' },
    });
    expect(createB.ok(), await createB.text()).toBeTruthy();

    const listOwn = await pageA.request.get(`/api/inventori/aset?q=${encodeURIComponent(kodA)}`);
    expect(listOwn.ok()).toBeTruthy();
    const ownJson = await listOwn.json();
    expect(ownJson.total).toBe(1);

    const listCross = await pageA.request.get(`/api/inventori/aset?q=${encodeURIComponent(kodB)}`);
    expect(listCross.ok()).toBeTruthy();
    const crossJson = await listCross.json();
    expect(crossJson.total, 'Unit A tidak patut nampak aset Unit B').toBe(0);

    await ctxA.close();
    await ctxB.close();
  });
});
