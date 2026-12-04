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
});
