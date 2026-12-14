import { test, expect } from '@playwright/test';
import { loginAsAdmin, solveCaptcha } from '../helpers/auth';

/**
 * Smoke SoD nipis: preset permohonan — penulis (PEGAWAI, tiada .lulus) ditolak pada DILULUSKAN.
 */
test.describe('SoD smoke (preset permohonan)', () => {
  test('penulis tanpa .lulus → 403/400 pada DILULUSKAN', async ({ browser }) => {
    test.setTimeout(120_000);
    test.skip(
      !process.env.ADMIN_PASSWORD && !process.env.E2E_ADMIN_PASSWORD,
      'ADMIN_PASSWORD / E2E_ADMIN_PASSWORD diperlukan',
    );

    const adminPage = await browser.newPage();
    await loginAsAdmin(adminPage);

    const kod = `e2e_sod_${Date.now().toString(36)}`;
    const created = await adminPage.request.post('/api/admin/module-wizard/create-from-preset', {
      data: {
        preset_id: 'permohonan',
        kod,
        nama: 'E2E SoD Permohonan',
      },
    });
    if (!created.ok()) {
      await adminPage.close();
      test.skip(true, `Preset permohonan tidak tersedia: ${await created.text()}`);
      return;
    }

    const emel = `e2e-sod-penulis-${Date.now().toString(36)}@samara.test`;
    const pw = 'E2e#Penulis2026!';
    const pw2 = 'E2e#Penulis2026b!';
    const cu = await adminPage.request.post('/api/admin/pengguna', {
      data: {
        nama_penuh: 'E2E Penulis SoD',
        emel,
        kata_laluan: pw,
        roles: ['PEGAWAI'],
      },
    });
    expect(cu.ok() || cu.status() === 201 || cu.status() === 400, await cu.text()).toBeTruthy();
    await adminPage.close();

    const ctx = await browser.newContext();
    const page = await ctx.newPage();
    const { token, answer } = await solveCaptcha(page);
    const login = await page.request.post('/api/auth/login', {
      data: { emel, kata_laluan: pw, captcha_token: token, captcha_answer: answer },
    });
    expect(login.ok(), await login.text()).toBeTruthy();
    const lj = await login.json();
    if (lj.must_change_password) {
      const ch = await page.request.post('/api/auth/change-password', {
        data: { kata_laluan_lama: pw, kata_laluan_baharu: pw2 },
      });
      expect(ch.ok(), await ch.text()).toBeTruthy();
    }

    const row = await page.request.post(`/api/registry/${kod}`, {
      data: {
        tajuk: 'Permohonan E2E SoD',
        pemohon: 'E2E Penulis SoD',
        tujuan: 'Ujian SoD e2e',
        tarikh_mohon: '2026-12-14',
        status: 'BARU',
      },
    });
    // Jika PEGAWAI tiada .urus pada modul baharu → skip (bukan kegagalan SoD)
    if (row.status() === 403) {
      await ctx.close();
      test.skip(true, 'PEGAWAI tiada kebenaran urus modul baharu — SoD penuh = UAT manual');
      return;
    }
    expect(row.ok(), await row.text()).toBeTruthy();
    const id = (await row.json()).id;

    const patch = await page.request.patch(`/api/registry/${kod}/${id}`, {
      data: { status: 'DILULUSKAN' },
    });
    expect([400, 403].includes(patch.status()), await patch.text()).toBeTruthy();

    await ctx.close();
  });
});
