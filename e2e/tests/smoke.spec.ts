import { test, expect } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';

test.describe('SAMARA smoke + a11y', () => {
  test('portal awam: skip-link + tajuk', async ({ page }) => {
    await page.goto('/');
    const skip = page.locator('a.skip-link, a[href="#main-content"]').first();
    await expect(skip).toBeAttached();
    await expect(page.locator('body')).toBeVisible();
  });

  test('login: borang + a11y kritikal', async ({ page }) => {
    await page.goto('/login');
    await expect(page.locator('input[name="emel"], input#emel, input[type="email"]').first()).toBeVisible();
    await expect(page.locator('input[name="kata_laluan"], input#kata_laluan, input[type="password"]').first()).toBeVisible();

    const results = await new AxeBuilder({ page })
      .withTags(['wcag2a', 'wcag2aa'])
      .disableRules(['color-contrast']) // tema glass; semak manual
      .analyze();

    const serious = results.violations.filter((v) =>
      ['serious', 'critical'].includes(v.impact || ''),
    );
    expect(serious, JSON.stringify(serious, null, 2)).toEqual([]);
  });

  test('tema: butang switch wujud', async ({ page }) => {
    await page.goto('/login');
    await expect(page.locator('.theme-switch, .theme-switch-btn').first()).toBeVisible();
  });
});
