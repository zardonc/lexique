import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { openSettings } from './interface-controls';

for (const label of ['取词快捷键', '截图快捷键']) {
  test(`${label} records a pressed shortcut instead of typed text`, async ({ page }) => {
    await nativeFixture(page);
    await page.goto('/');
    await openSettings(page, 'shortcuts');
    const field = page.getByLabel(label, { exact: true });
    await expect(field).toBeEnabled();
    await field.press('Alt+s');
    await expect(field).toHaveValue('Alt+S');
    await expect(field).toHaveAttribute('readonly', '');
    await field.press('Control+Alt+Shift+1');
    await expect(field).toHaveValue('Ctrl+Alt+Shift+1');
    await field.press('Meta+k');
    await expect(field).toHaveValue('Super+K');
    await field.press('Control+F8');
    await expect(field).toHaveValue('Ctrl+F8');
    await field.press('Alt');
    await field.press('Shift+s');
    await field.press('Enter');
    await expect(field).toHaveValue('Ctrl+F8');
    expect(await page.evaluate(() => window.testNative.calls.filter(call => call.args?.shortcut).length)).toBe(0);
    await field.press('Tab');
    await expect(page.getByRole('button', { name: `保存${label}`, exact: true })).toBeFocused();
    await page.keyboard.press('Shift+Tab');
    await expect(field).toBeFocused();
  });
}
