import type { SyncView } from '../src/platform/sync';
export const syncView: SyncView = { state: 'synced', cleanup_pending: false, pending: 3, conflicts: 0, interval_minutes: 5,
  epoch: 1, replicas: [],
  provider: 'google_drive', available_providers: ['google_drive'],
  dataset_id: '1'.repeat(32), replica_id: '2'.repeat(32), folder_id: 'folder-one', folder_name: 'Lexique Sync', account_email: 'fixture@example.invalid',
  last_sync_at: '2026-12-01T10:00:00Z', replica_rotated: false, client_mode: 'external', default_client_available: true, datasets: [], created_folder_id: null, report: null, error: null };
export const datasetRoots = [
  { folder_id: 'folder-one', name: 'Lexique Sync', dataset_id: '1'.repeat(32), modified_time: '2026-12-01T10:00:00Z' },
  { folder_id: 'folder-two', name: 'Other device', dataset_id: '3'.repeat(32), modified_time: '2026-11-30T10:00:00Z' },
] as const;
export const preview = { local: { vocabulary: 12, grammar: 3, categories: 4, recent_update: '2026-12-01T09:00:00Z' },
  remote: { summary: { vocabulary: 8, grammar: 2, categories: 5, recent_update: '2026-11-30T08:00:00Z' }, ready: true,
    report: { status: 'up_to_date', applied: 10, published: 0, pending: 0, conflicts: 0, detail: null } } } as const;
