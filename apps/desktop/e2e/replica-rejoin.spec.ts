import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { preview, syncView } from './sync-fixture';

for (const provider of ['google_drive', 'onedrive'] as const) for (const choice of ['merge', 'replace_local'] as const) {
  test(`retired desktop ${provider} requires protection and an explicit ${choice}`, async ({ page }) => {
    const isolated = { ...syncView, provider, available_providers: ['google_drive', 'onedrive'], state: 'replica_retired',
      error: 'Cloud epoch 2 retired this replica. Local learning was retained.' };
    const completed = { operation: 'rejoin-backup', state: 'completed', phase: null, cancel_requested: false, error: null,
      result: { destination: 'C:/Backups/retained.lexique-backup', byte_length: 48000, created_at: 1794528000,
        counts: { vocabulary: 12, grammar: 3, categories: 4, cards: 24, ratings: 10, batches: 0, custom_dictionaries: 0, legacy_audio: 0,
          included_audio_versions: 0, included_legacy_audio: 0, audio_files: 0, source_missing_audio: 0, source_invalid_audio: 0 } } };
    await nativeFixture(page, { sync_status: [{ value: isolated }], 'sync_action:preview': [{ value: { kind: 'preview', data: preview } }],
      'sync_action:connect': [{ value: { kind: 'status', data: { ...syncView, provider, pending: 0, epoch: 2, replica_id: '4'.repeat(32) } } }],
      backup_export_start: [{ error: 'Backup destination unavailable' }, { value: completed }] });
    await page.goto('/'); await page.getByRole('button', { name: '设置', exact: true }).click();
    await page.getByRole('tab', { name: '云端同步', exact: true }).click();
    const open = page.getByRole('button', { name: '重新配置此副本', exact: true });
    await open.click(); const dialog = page.getByRole('dialog', { name: '重新配置此副本' });
    await expect(dialog).toContainText('Cloud epoch 2'); await expect(dialog).toContainText('未发操作: 3');
    await expect(dialog.getByRole('region', { name: '本机', exact: true })).toContainText('12');
    await expect(dialog.getByRole('button', { name: '确认选择', exact: true })).toBeDisabled();
    await dialog.getByRole('button', { name: '关闭', exact: true }).click();
    expect(await page.evaluate(() => window.testNative.calls.filter((c) => c.command === 'sync_action' &&
      (c.args?.action as { action: string }).action === 'connect'))).toHaveLength(0);
    await open.click();
    if (choice === 'merge') {
      await dialog.getByRole('button', { name: '创建完整备份', exact: true }).click();
      await expect(dialog.getByRole('alert')).toContainText('Backup destination unavailable');
      await expect(dialog.getByRole('button', { name: '确认选择', exact: true })).toBeDisabled();
      await dialog.getByRole('button', { name: '创建完整备份', exact: true }).click();
      await expect(dialog.getByRole('status')).toContainText('retained.lexique-backup');
    } else await dialog.getByRole('checkbox', { name: '我理解所选重配操作并确认继续', exact: true }).check();
    await dialog.getByRole('radio', { name: choice === 'merge' ? '保留本机数据并与云端合并' : '用云端最新状态替换本机', exact: true }).check();
    await expect(dialog.getByRole('radio')).toHaveCount(2);
    await dialog.getByRole('button', { name: '确认选择', exact: true }).click();
    await expect(dialog).not.toBeVisible();
    expect(await page.evaluate(() => window.testNative.calls.filter((c) => c.command === 'sync_action' &&
      (c.args?.action as { action: string }).action === 'connect').map((c) => c.args?.action)))
      .toEqual([{ action: 'connect', folder_id: 'folder-one', choice }]);
  });
}
