import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';

for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) {
  test(`${theme} search and translation use one themed focus border`, async ({ page }, testInfo) => {
    await nativeFixture(page, { interface_preferences: [{ value: { locale: 'zh', theme } }] });
    await page.goto('/');
    const primary = await page.locator('.command-lookup').evaluate((button) => getComputedStyle(button).backgroundColor);
    const search = page.locator('.command-capsule input');
    await search.click();
    await expect(search).toHaveCSS('outline-style', 'none');
    await expect(search).toHaveCSS('border-top-color', primary);
    await expect(search).toHaveCSS('box-shadow', 'none');
    await page.locator('.sidebar [data-page="5"]').click();
    const translation = page.locator('.translation-source textarea');
    await translation.click();
    await expect(translation).toHaveCSS('outline-style', 'none');
    await expect(translation).toHaveCSS('border-top-color', primary);
    await expect(translation).toHaveCSS('box-shadow', 'none');
    await page.screenshot({ path: testInfo.outputPath('translation-focus.png') });
  });
}
