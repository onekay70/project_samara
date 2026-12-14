import { test, expect } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { loginAsAdmin } from '../helpers/auth';

test.describe('Admin chrome + a11y', () => {
  test.beforeEach(async ({ page }) => {
    test.skip(
      !process.env.ADMIN_PASSWORD && !process.env.E2E_ADMIN_PASSWORD,
      'ADMIN_PASSWORD / E2E_ADMIN_PASSWORD diperlukan untuk e2e admin',
    );
    await loginAsAdmin(page);
  });

  for (const path of [
    '/admin/dashboard',
    '/admin/audit',
    '/admin/emel',
    '/admin/dual-control',
    '/admin/insiden',
  ]) {
    test(`${path}: sidebar + axe kritikal`, async ({ page }) => {
      await page.goto(path);
      await expect(page.locator('#sidebar, .sidebar').first()).toBeVisible();
      await expect(page.locator('a.skip-link, a[href="#main-content"]').first()).toBeAttached();

      const results = await new AxeBuilder({ page })
        .withTags(['wcag2a', 'wcag2aa'])
        .disableRules(['color-contrast'])
        .analyze();
      const serious = results.violations.filter((v) =>
        ['serious', 'critical'].includes(v.impact || ''),
      );
      expect(serious, JSON.stringify(serious, null, 2)).toEqual([]);
    });
  }

  test('/admin/audit: klik Mail Logs + anak panah kekal pada tab + axe', async ({ page }) => {
    await page.goto('/admin/audit');
    const mailTab = page.getByRole('tab', { name: /Mail Logs/i });
    const auditTab = page.getByRole('tab', { name: /Audit Trail/i });
    await mailTab.click();
    await expect(mailTab).toHaveAttribute('aria-selected', 'true');
    await expect(page.locator('#panel-mail')).toBeVisible();
    await expect(page.locator('#panel-audit')).toBeHidden();
    await expect(mailTab).toBeFocused();

    const resultsMail = await new AxeBuilder({ page })
      .withTags(['wcag2a', 'wcag2aa'])
      .disableRules(['color-contrast'])
      .analyze();
    const seriousMail = resultsMail.violations.filter((v) =>
      ['serious', 'critical'].includes(v.impact || ''),
    );
    expect(seriousMail, JSON.stringify(seriousMail, null, 2)).toEqual([]);

    await page.keyboard.press('ArrowRight');
    await expect(auditTab).toBeFocused();
    await expect(auditTab).toHaveAttribute('aria-selected', 'true');
    await expect(page.locator('#panel-audit')).toBeVisible();
    await expect(page.locator('#panel-mail')).toBeHidden();

    await page.keyboard.press('ArrowRight');
    await expect(mailTab).toBeFocused();
    await expect(mailTab).toHaveAttribute('aria-selected', 'true');

    await page.keyboard.press('ArrowLeft');
    await expect(auditTab).toBeFocused();
    await expect(auditTab).toHaveAttribute('aria-selected', 'true');
  });
});
