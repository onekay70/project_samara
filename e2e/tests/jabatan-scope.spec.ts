import { test, expect, APIRequestContext, Browser } from '@playwright/test';
import { loginAsAdmin } from '../helpers/auth';

const PW_SEED = process.env.E2E_PEGAWAI_PASSWORD || 'E2e#Pegawai2026!';
const PW_ACTIVE = process.env.E2E_PEGAWAI_PASSWORD_NEXT || 'E2e#Pegawai2026b!';

async function captchaSolve(request: APIRequestContext) {
  const cap = await request.get('/api/auth/captcha');
  expect(cap.ok()).toBeTruthy();
  const body = await cap.json();
  const token = String(body.token);
  const q = String(body.question || '');
  const nums = (q.match(/\d+/g) || []).map(Number);
  if (nums.length < 2) throw new Error(`CAPTCHA tidak dijangka: ${q}`);
  const answer = /[−\-]/.test(q) ? Math.max(0, nums[0] - nums[1]) : nums[0] + nums[1];
  return { token, answer };
}

async function apiLogin(request: APIRequestContext, emel: string, pw: string) {
  const { token, answer } = await captchaSolve(request);
  const loginRes = await request.post('/api/auth/login', {
    data: {
      emel,
      kata_laluan: pw,
      captcha_token: token,
      captcha_answer: answer,
    },
  });
  if (!loginRes.ok()) {
    throw new Error(`Login gagal ${emel} (${loginRes.status()}): ${await loginRes.text()}`);
  }
  return loginRes.json();
}

/** Cipta pegawai (idempotent) melalui Super Admin; pulangkan kata laluan aktif. */
async function provisionPegawai(
  browser: Browser,
  adminRequest: APIRequestContext,
  emel: string,
  jabatan: string,
): Promise<string> {
  const create = await adminRequest.post('/api/admin/pengguna', {
    data: {
      nama_penuh: `E2E ${jabatan}`,
      emel,
      jabatan,
      kata_laluan: PW_SEED,
      roles: ['PEGAWAI'],
    },
  });
  const created = create.status() === 201 || create.status() === 200;
  if (!created && create.status() !== 400) {
    throw new Error(`Cipta ${emel} gagal (${create.status()}): ${await create.text()}`);
  }

  const ctx = await browser.newContext();
  const page = await ctx.newPage();
  const req = page.request;

  let usedPw = PW_SEED;
  let login: { must_change_password?: boolean };
  try {
    login = await apiLogin(req, emel, PW_SEED);
    usedPw = PW_SEED;
  } catch {
    login = await apiLogin(req, emel, PW_ACTIVE);
    usedPw = PW_ACTIVE;
  }

  try {
    if (login?.must_change_password) {
      const ch = await req.post('/api/auth/change-password', {
        data: {
          kata_laluan_lama: usedPw,
          kata_laluan_baharu: PW_ACTIVE,
        },
      });
      expect(ch.ok(), await ch.text()).toBeTruthy();
      usedPw = PW_ACTIVE;
    }
  } finally {
    await ctx.close();
  }
  void created;
  return usedPw;
}

test.describe('Skop jabatan Unit A vs B', () => {
  test('Unit A tidak nampak aset ciptaan Unit B', async ({ browser }) => {
    test.setTimeout(120_000);
    test.skip(
      !process.env.ADMIN_PASSWORD && !process.env.E2E_ADMIN_PASSWORD,
      'ADMIN_PASSWORD / E2E_ADMIN_PASSWORD diperlukan',
    );

    const emelA = process.env.E2E_PEGAWAI_A_EMEL || 'e2e-unit-a@samara.test';
    const emelB = process.env.E2E_PEGAWAI_B_EMEL || 'e2e-unit-b@samara.test';

    const adminPage = await browser.newPage();
    await loginAsAdmin(adminPage);

    const pwA = await provisionPegawai(browser, adminPage.request, emelA, 'Unit A');
    // Pastikan sesi admin masih sah selepas provision (cipta user tidak logout admin)
    const pwB = await provisionPegawai(browser, adminPage.request, emelB, 'Unit B');
    await adminPage.close();

    const ctxA = await browser.newContext();
    const pageA = await ctxA.newPage();
    await apiLogin(pageA.request, emelA, pwA);

    const kodA = `E2E-A-${Date.now().toString(36)}`;
    const createA = await pageA.request.post('/api/inventori/aset', {
      data: { kod: kodA, nama: 'Aset E2E Unit A', status: 'AKTIF' },
    });
    expect(createA.ok(), await createA.text()).toBeTruthy();

    const ctxB = await browser.newContext();
    const pageB = await ctxB.newPage();
    await apiLogin(pageB.request, emelB, pwB);

    const kodB = `E2E-B-${Date.now().toString(36)}`;
    const createB = await pageB.request.post('/api/inventori/aset', {
      data: { kod: kodB, nama: 'Aset E2E Unit B', status: 'AKTIF' },
    });
    expect(createB.ok(), await createB.text()).toBeTruthy();

    const listOwn = await pageA.request.get(`/api/inventori/aset?q=${encodeURIComponent(kodA)}`);
    expect(listOwn.ok()).toBeTruthy();
    expect((await listOwn.json()).total).toBe(1);

    const listCross = await pageA.request.get(`/api/inventori/aset?q=${encodeURIComponent(kodB)}`);
    expect(listCross.ok()).toBeTruthy();
    expect((await listCross.json()).total, 'Unit A tidak patut nampak aset Unit B').toBe(0);

    await ctxA.close();
    await ctxB.close();
  });
});
