import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { z } from 'zod';
import { conflictValueSchema, syncCardHistorySchema, syncConflictSchema, syncIdentifier, syncIdentity, syncIso, syncResolutionSchema } from './sync-protocol';

const count = z.number().int().nonnegative().safe();
const interval = z.union([z.literal(0), z.literal(5), z.literal(15), z.literal(30)]);
export const syncProviderSchema = z.enum(['google_drive', 'onedrive']);
export type SyncProvider = z.infer<typeof syncProviderSchema>;
const remoteRootId = z.string().min(1).max(256).regex(/^[A-Za-z0-9_.:!-]+$/);
const dataset = z.object({ folder_id: remoteRootId, name: z.string(), dataset_id: syncIdentity, modified_time: syncIso.nullable() }).strict().readonly();
const report = z.object({ status: z.enum(['up_to_date', 'pending_upload', 'waiting_for_complete_batch', 'needs_first_connect', 'quarantined', 'replica_retired', 'membership_changed']),
  applied: count, published: count, pending: count, conflicts: count, detail: z.string().nullable() }).strict().readonly();
const state = z.enum(['disconnected', 'needs_first_connect', 'authorizing', 'syncing', 'synced', 'pending_upload', 'waiting_for_complete_batch',
  'quarantined', 'upgrade_required', 'cancelled', 'configuration_needed', 'reauthorization_needed', 'offline', 'unavailable', 'replica_retired', 'membership_changed']);
const replica = z.object({ replica_id: syncIdentity, platform: z.enum(['windows', 'macos', 'web']).nullable(),
  first_sync_at: syncIso.nullable(), last_sync_at: syncIso.nullable(), active: z.boolean() }).strict().readonly();
export const syncViewSchema = z.object({ state, cleanup_pending: z.boolean(), pending: count, conflicts: count, interval_minutes: interval,
  epoch: z.number().int().positive().default(1), replicas: z.array(replica).readonly().default([]),
  provider: syncProviderSchema, available_providers: z.array(syncProviderSchema).nonempty().readonly(),
  dataset_id: syncIdentity, replica_id: syncIdentity, folder_id: remoteRootId.nullable(), folder_name: z.string().nullable(), account_email: z.string().nullable(),
  last_sync_at: syncIso.nullable(), replica_rotated: z.boolean(), client_mode: z.enum(['external', 'byo']),
  default_client_available: z.boolean(), datasets: z.array(dataset).readonly(),
  created_folder_id: remoteRootId.nullable(), report: report.nullable(), error: z.string().nullable() }).strict().readonly();
const summary = z.object({ vocabulary: count, grammar: count, categories: count, recent_update: syncIso.nullable() }).strict().readonly();
export const syncPreviewSchema = z.object({ local: summary, local_empty: z.boolean().default(false), remote: z.object({ summary, ready: z.boolean(), report }).strict().readonly().nullable() }).strict().readonly();
const resolveFields = { action: z.literal('resolve'), conflict_id: syncIdentifier };
export const googleClientIdPattern = '[A-Za-z0-9_.\\-]+\\.apps\\.googleusercontent\\.com';
export const googleClientSecretPattern = '[!-~]+';
export const googleClientIdMaxLength = 512;
export const googleClientSecretMaxLength = 4096;
export const onedriveClientIdPattern = '[A-Fa-f0-9]{8}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{12}';
const clientConfiguration = z.union([
  z.object({ action: z.literal('client'), client_id: z.string().regex(new RegExp(`^${onedriveClientIdPattern}$`)),
    client_secret: z.null() }).strict().readonly(),
  z.object({ action: z.literal('client'), client_id: z.string().max(googleClientIdMaxLength).regex(new RegExp(`^${googleClientIdPattern}$`)),
    client_secret: z.string().min(1).max(googleClientSecretMaxLength).regex(new RegExp(`^${googleClientSecretPattern}$`)) }).strict().readonly(),
  z.object({ action: z.literal('client'), client_id: z.null(), client_secret: z.null() }).strict().readonly(),
]);
export const syncActionSchema = z.union([
  z.object({ action: z.literal('retire_replica'), replica_id: syncIdentity, confirmed: z.boolean() }).strict().readonly(),
  z.object({ action: z.literal('provider'), provider: syncProviderSchema }).strict().readonly(),
  ...(['manual', 'oauth_start', 'oauth_cancel', 'disconnect', 'datasets', 'create_dataset', 'conflicts', 'media_anomalies'] as const).map((action) => z.object({ action: z.literal(action) }).strict().readonly()),
  z.object({ action: z.literal('preview'), folder_id: remoteRootId.nullable() }).strict().readonly(),
  z.object({ action: z.literal('connect'), folder_id: remoteRootId.nullable(), choice: z.enum(['merge', 'replace_local', 'new_dataset']) }).strict().readonly().refine((value) => value.folder_id !== null || value.choice === 'new_dataset'),
  z.object({ action: z.literal('interval'), minutes: interval }).strict().readonly(),
  clientConfiguration,
  z.object({ action: z.literal('history'), limit: z.number().int().min(1).max(100) }).strict().readonly(),
  z.object({ action: z.literal('card_history'), card_sync_id: syncIdentity }).strict().readonly(),
  z.object({ ...resolveFields, selected_op_id: syncIdentifier }).strict().readonly(),
  z.object({ ...resolveFields, result: conflictValueSchema }).strict().readonly(),
  z.object({ action: z.literal('repair'), choice: z.enum(['recheck', 'new_dataset']) }).strict().readonly(),
]);
export const syncResponseSchema = z.discriminatedUnion('kind', [
  z.object({ kind: z.literal('accepted'), data: z.object({ started: z.boolean() }).strict().readonly() }).strict().readonly(),
  z.object({ kind: z.literal('status'), data: syncViewSchema }).strict().readonly(),
  z.object({ kind: z.literal('datasets'), data: z.array(dataset).readonly() }).strict().readonly(),
  z.object({ kind: z.literal('preview'), data: syncPreviewSchema }).strict().readonly(),
  z.object({ kind: z.literal('history'), data: z.array(z.object({ started_at: syncIso, finished_at: syncIso, status: state,
    applied: count, published: count, pending: count, error: z.string().nullable() }).strict().readonly()).readonly() }).strict().readonly(),
  z.object({ kind: z.literal('conflicts'), data: z.array(syncConflictSchema).readonly() }).strict().readonly(),
  z.object({ kind: z.literal('card_history'), data: z.array(syncCardHistorySchema).readonly() }).strict().readonly(),
  z.object({ kind: z.literal('resolution'), data: syncResolutionSchema }).strict().readonly(),
  z.object({ kind: z.literal('media_anomalies'), data: z.array(z.object({ path: z.string(), reason: z.string() }).strict().readonly()).readonly() }).strict().readonly(),
]);
export type SyncView = z.infer<typeof syncViewSchema>;
export type SyncAction = z.infer<typeof syncActionSchema>;
export type SyncResponse = z.infer<typeof syncResponseSchema>;
export type SyncPreview = z.infer<typeof syncPreviewSchema>;
export const syncRuntime = {
  async syncStatus(): Promise<SyncView | null> { return isTauri() ? syncViewSchema.parse(await invoke('sync_status')) : null; },
  async syncAction(action: SyncAction): Promise<SyncResponse> {
    if (!isTauri()) throw new Error('Google Drive synchronization is available in the desktop app only');
    const request = syncActionSchema.parse(action);
    const response = syncResponseSchema.parse(await invoke('sync_action', { action: request }));
    const expected = { retire_replica: 'status', provider: 'status', manual: 'accepted', oauth_start: 'accepted', oauth_cancel: 'accepted', datasets: 'datasets', preview: 'preview', history: 'history', conflicts: 'conflicts', card_history: 'card_history', resolve: 'resolution', media_anomalies: 'media_anomalies', disconnect: 'status', create_dataset: 'status', connect: 'status', interval: 'status', client: 'status', repair: 'status' }[request.action];
    if (response.kind !== expected) throw new Error('Unexpected synchronization response kind');
    if (request.action === 'resolve' && response.kind === 'resolution' && response.data.operation.payload.conflict_id !== request.conflict_id) throw new Error('Resolution response identity differs from the request');
    return response;
  },
  async onSyncStatus(callback: (value: SyncView) => void, failed: (cause: unknown) => void) {
    if (!isTauri()) return () => {};
    return listen('lexique-sync-status', (event) => {
      const value = syncViewSchema.safeParse(event.payload);
      if (value.success) callback(value.data); else failed(value.error);
    });
  },
};
