import { JsonEntry } from './wasm';
import type { SyncView, SyncAction, SyncResponse, SyncPreview } from '../platform/sync';
import { syncViewSchema, syncActionSchema, syncResponseSchema } from '../platform/sync';
import { readState, randomId } from './state';
import type { StoredRating, WebContext } from './state';
import { readStores, commitWrites, countRecords, STORES } from './database';
import type { Binding, Batch, HistoryRecord, OperationRecord, CloudProvider } from './sync-types';
import { cloudSession, ReloginRequired, forgetCloudSession } from './cloud-auth';
import { GoogleDrive } from './google-drive';
import { OneDrive } from './onedrive';
import { datasets, readRemote, bindingMatches, selectCheckpoint } from './sync-remote';
import type { Metadata } from './sync-remote';
import { metadata, saveMetadata, freeze, publish, checkpoint, publishCheckpoint, pendingOrigins } from './sync-batches';
import { applyRemote, resequenceOperations, cachedDirectory, resolveConflict } from './sync-pull';
import { exportSnapshot } from './snapshot';
import { effectiveBinding, roster, acknowledge, retire, installRetirement, ReplicaRetired, MembershipChanged } from './sync-membership';
import type { Reconfiguration } from './sync-membership';
import { prepareCheckpoint } from './sync-batches';
import { collect } from './sync-gc';
import { providerHints } from './provider-catalog';
import type { ProviderHint } from './provider-catalog';

export class CloudSync {
  private readonly listeners = new Map<(view: SyncView) => void, (cause: unknown) => void>();
  constructor(private readonly context: () => Promise<WebContext>) {}
  async status(): Promise<SyncView> {
    const context = await this.context(), state = await readState(context.db), rows = await readStores(context.db, ['metadata', 'sync_conflicts']);
    const metadata = rows.get('metadata') as { key: string; value: unknown }[], binding = metadata.find((row) => row.key === 'sync_binding')?.value as Binding | undefined;
    const saved = metadata.find((row) => row.key === 'sync_status')?.value as Partial<SyncView> | undefined;
    const conflicts = (rows.get('sync_conflicts') as { resolved_by_op: string | null }[]).filter((row) => row.resolved_by_op === null).length;
    const pending = await countRecords(context.db, 'sync_outbox');
    const hints = await providerHints(), provider = selectedProvider(metadata, binding, hints);
    return syncViewSchema.parse({ state: binding ? 'pending_upload' : 'disconnected', cleanup_pending: false, pending,
      conflicts, interval_minutes: 0, epoch: state.sync.epoch, replicas: metadata.find((row) => row.key === 'sync_replicas')?.value ?? [], dataset_id: state.sync.dataset_id,
      replica_id: state.sync.replica_id, ...connectionFields(binding), last_sync_at: null, replica_rotated: false, client_mode: 'external',
      datasets: [], created_folder_id: null, report: null, error: null, ...saved, provider,
      available_providers: hints.filter((row) => row.login_enabled).map((row) => row.provider),
      default_client_available: hints.some((row) => row.provider === provider && row.login_enabled),
      ...pendingState(saved, pending), ...isolationFields(metadata, saved?.error) });
  }
  async subscribe(callback: (view: SyncView) => void, failed: (cause: unknown) => void) {
    this.listeners.set(callback, failed);
    try { callback(await this.status()); } catch (cause) { failed(cause); }
    return () => { this.listeners.delete(callback); };
  }
  async refresh() { const view = await this.status(); for (const callback of this.listeners.keys()) callback(view); return view; }
  failed(cause: unknown) { for (const callback of this.listeners.values()) callback(cause); }
  private async transition(value: Partial<SyncView>) {
    const context = await this.context(), rows = await readStores(context.db, ['metadata']);
    await saveMetadata(context, 'sync_status', { ...metadata<Partial<SyncView>>(rows, 'sync_status'), ...value });
    await this.refresh(); context.changed();
  }
  private async authorized(force = true) {
    const context = await this.context(), rows = await readStores(context.db, ['metadata']);
    const binding = metadata<Binding>(rows, 'sync_binding');
    const hints = await providerHints(), provider = selectedProvider(rows.get('metadata') as { key: string; value: unknown }[], binding, hints);
    if (!hints.some((row) => row.provider === provider && row.login_enabled)) throw new Error('The selected cloud provider is unavailable in this deployment.');
    const session = await cloudSession(provider, force);
    if (binding && binding.account_sub !== session.sub) throw new ReloginRequired('Cloud account changed. This library remains bound to its original account.');
    return { context, session, binding, provider, drive: provider === 'onedrive' ? new OneDrive(context, session.sub) : new GoogleDrive(context, session.sub) };
  }
  private async lock<T>(run: () => Promise<T>): Promise<T> {
    if (!navigator.locks) throw new Error('This browser does not support Web Locks required for safe synchronization.');
    return navigator.locks.request('lexique-cloud-sync', { mode: 'exclusive' }, run);
  }
  private async guard<T>(run: () => Promise<T>): Promise<T> {
    try { return await run(); }
    catch (cause) {
      const state = cause instanceof ReplicaRetired ? 'replica_retired' : cause instanceof MembershipChanged || /Concurrent membership transitions|Membership (epoch|parent) gap/.test(String(cause)) ? 'membership_changed' : cause instanceof ReloginRequired ? 'reauthorization_needed' : /Unsupported.*version|Unsupported.*encryption/.test(String(cause)) ? 'upgrade_required' : 'unavailable';
      await this.transition({ state, error: String(cause) }); throw cause;
    }
  }
  async discover() {
    return this.guard(async () => { const { context, drive, session, binding } = await this.authorized(), found = await datasets(context, drive);
      await this.transition({ datasets: found, account_email: session.email, ...!binding ? { state: 'needs_first_connect' as const } : {}, error: null }); return found; });
  }
  async connect(choice: 'merge' | 'replace_local' | 'new_dataset', folder: string | null, revision?: number) {
    return this.lock(() => this.guard(async () => {
      const context = await this.context(), rows = await readStores(context.db, ['metadata']);
      const isolated = metadata<Reconfiguration>(rows, 'sync_reconfiguration');
      if (isolated) return this.rejoin({ choice, folder, revision }, isolated);
      await this.transition({ state: 'syncing', error: null });
      const auth = await this.authorized();
      await this.validateReplacement(auth.context, choice, revision);
      if (choice === 'new_dataset') { await this.create(auth); return this.status(); }
      return this.connectExisting(auth, { choice, folder, revision });
    }));
  }
  private async validateReplacement(context: WebContext, choice: string, revision: number | undefined) {
    if (choice !== 'replace_local' || revision !== undefined) return;
    const state = await readState(context.db);
    if ([state.records, state.grammar, state.categories, state.cards].some((rows) => rows.length)) throw new Error('Prepare a backup and confirm library replacement first.');
  }
  private async connectExisting(auth: Awaited<ReturnType<CloudSync['authorized']>>, { choice, folder, revision }: { choice: 'merge' | 'replace_local'; folder: string | null; revision?: number }) {
      if (!folder) throw new Error('Choose a cloud dataset');
      const found = (await datasets(auth.context, auth.drive)).find((row) => row.folder_id === folder);
      if (!found) throw new Error('Selected dataset is no longer available. Check the same Application ID on desktop and Web for OneDrive, or the same Google project.');
      const metaFile = (await auth.drive.find({ parent: folder, name: 'dataset.json' }))[0];
      const info = auth.context.core.bytes<Metadata>(JsonEntry.datasetMetadata, await auth.drive.bytes(metaFile.id));
      const binding: Binding = { provider: auth.provider, account_sub: auth.session.sub, account_email: auth.session.email,
        dataset_id: info.dataset_id, remote_root_id: folder, name: found.name, epoch: info.epoch };
      if (auth.binding && !bindingMatches(auth.binding, binding)) throw new Error('This library already has an active cloud target');
      const remote = await readRemote(auth.context, auth.drive, { binding });
      const effective = await effectiveBinding(auth.context, remote, binding);
      const result = await applyRemote(auth.context, remote, { binding: effective, first: choice, revision });
      if (remote.anomalies.length || result.waiting) { await this.finish(result, remote.anomalies.length); return this.status(); }
      await saveMetadata(auth.context, 'sync_replicas', roster(auth.context, remote));
      await checkpoint(auth.context, auth.drive, effective); await this.confirm(); await this.finish(result, 0); return this.status();
  }
  private async create(auth: Awaited<ReturnType<CloudSync['authorized']>>) {
    const { context, drive, session } = auth, captured = await readStores(context.db, STORES);
    let draft = metadata<{ binding: Binding; info: Metadata }>(captured, 'sync_new_dataset');
    if (auth.binding && (!draft || !bindingMatches(auth.binding, draft.binding))) throw new Error('This library already has an active cloud target');
    if (!draft) { const dataset_id = randomId(); draft = { binding: { provider: auth.provider, account_sub: session.sub, account_email: session.email,
      dataset_id, remote_root_id: 'root', name: `Lexique-${dataset_id}`, epoch: 1 }, info: { protocol_version: 1, dataset_id, epoch: 1,
      encryption: 'none', created_at: new Date().toISOString(), created_by_replica: randomId() } }; await saveMetadata(context, 'sync_new_dataset', draft); }
    if (draft.binding.provider !== auth.provider || draft.binding.account_sub !== session.sub) throw new ReloginRequired('New dataset belongs to a different cloud account');
    if (draft.binding.remote_root_id === 'root') { const root = await drive.root(draft.binding); draft = { ...draft, binding: { ...draft.binding, remote_root_id: root } }; await saveMetadata(context, 'sync_new_dataset', draft); }
    const latestRows = await readStores(context.db, STORES), latest = await readState(context.db, latestRows), binding = draft.binding, pending = latestRows.get('sync_outbox') as OperationRecord[];
    let sync = { ...latest.sync, dataset_id: binding.dataset_id, epoch: binding.epoch }, rewritten = pending;
    if (latest.sync.dataset_id !== binding.dataset_id) {
      const replica = draft.info.created_by_replica;
      rewritten = resequenceOperations(pending, binding, replica);
      sync = { ...sync, replica_id: replica, next_seq: String(rewritten.length + 1) };
    }
    const operations = new Map(rewritten.map((op) => [op.op_id, op]));
    const ratings = (latestRows.get('ratings') as readonly StoredRating[]).flatMap((row) => {
      const rating = operations.get(row.sync_record.op_id), undo = row.undo_record && operations.get(row.undo_record.op_id);
      return rating || undo ? [{ store: 'ratings' as const, value: { ...row,
        ...rating && { sync_record: rating }, ...undo && { undo_record: undo } } }] : [];
    });
    await commitWrites(context.db, latest.local.revision, [{ store: 'metadata', value: { key: 'sync_binding', value: binding } },
      { store: 'metadata', value: { key: 'sync_pending_origins', value: pendingOrigins(latestRows, pending) } },
      { store: 'sync_state', value: sync },
      ...ratings,
      ...rewritten.map((op) => ({ store: 'sync_outbox' as const, value: op }))]);
    await drive.upload(binding, 'dataset.json', JSON.stringify(draft.info));
    const ready = metadata<Batch>(await readStores(context.db, ['metadata']), 'sync_checkpoint_batch');
    if (ready) await publishCheckpoint(context, drive, ready); else await checkpoint(context, drive, binding);
    await saveMetadata(context, 'sync_new_dataset', null); await this.confirm(); await this.finish({ applied: 0, waiting: false }, 0);
  }
  async manual() {
    return this.lock(() => this.guard(async () => {
      await this.requireActive();
      await this.transition({ state: 'syncing', error: null }); const auth = await this.authorized();
      if (!auth.binding) throw new Error('Connect this library to a cloud dataset first');
      const draft = metadata<{ binding: Binding }>(await readStores(auth.context.db, ['metadata']), 'sync_new_dataset');
      if (draft && bindingMatches(auth.binding, draft.binding)) { await this.create(auth); return; }
      if (draft) await saveMetadata(auth.context, 'sync_new_dataset', null);
      await this.catchUp(auth);
    }));
  }
  async upload() {
    return this.lock(() => this.guard(async () => {
      await this.requireActive();
      const auth = await this.authorized(false);
      if (!auth.binding) return;
      await this.transition({ state: 'syncing', error: null });
      await this.catchUp(auth);
    }));
  }
  private async catchUp(auth: Awaited<ReturnType<CloudSync['authorized']>>) {
    if (!auth.binding) throw new Error('Connect this library first');
    const remote = await readRemote(auth.context, auth.drive, { binding: auth.binding, previous: await cachedDirectory(auth.context) });
    auth.binding = await effectiveBinding(auth.context, remote, auth.binding);
    const result = await applyRemote(auth.context, remote, { binding: auth.binding });
    await saveMetadata(auth.context, 'sync_replicas', roster(auth.context, remote));
    if (remote.anomalies.length || result.waiting) { await this.finish(result, remote.anomalies.length); return; }
    await this.publishPending(auth); await this.confirm(); await collect(auth.context, auth.drive, auth.binding); await this.finish(result, 0);
  }
  private async requireActive() {
    const view = await this.status();
    if (view.state === 'replica_retired') throw new ReplicaRetired(view.error ?? 'Reconfigure this replica before synchronizing.');
  }
  private async rejoin({ choice, folder, revision }: { choice: 'merge' | 'replace_local' | 'new_dataset'; folder: string | null; revision?: number }, isolated: Reconfiguration) {
    if (choice === 'new_dataset' || revision === undefined) throw new ReplicaRetired('Prepare a complete backup or explicitly acknowledge reconfiguration first.');
    const auth = await this.authorized();
    if (!auth.binding || folder !== auth.binding.remote_root_id || !bindingMatches(auth.binding, { ...isolated.binding, epoch: auth.binding.epoch })) throw new ReplicaRetired('Reconfigure the bound cloud dataset.');
    const remote = await readRemote(auth.context, auth.drive, { binding: auth.binding });
    if (!remote.membership || remote.membership.epoch < isolated.member.epoch) throw new ReplicaRetired('The latest cloud membership is unavailable. Local learning was retained.');
    const binding = { ...auth.binding, epoch: remote.membership.epoch };
    const result = await applyRemote(auth.context, remote, { binding, first: choice, revision, rejoin: true,
      beforeInstall: async ({ snapshot, state, covered, heads }) => {
        const batch = await prepareCheckpoint(auth.context, { snapshot, state, binding, covered, heads });
        for (const object of batch.objects) await auth.drive.upload(binding, object.path, object.text);
        await auth.drive.upload(binding, `commits/${batch.manifest.commit_id}.json`, JSON.stringify(batch.manifest));
        const visible = await readRemote(auth.context, auth.drive, { binding });
        if (visible.membership?.commit_id !== remote.membership?.commit_id || visible.anomalies.length || !visible.checkpoints.some((row) => row.manifest.commit_id === batch.manifest.commit_id)) throw new ReplicaRetired('Reconfiguration checkpoint could not be verified. Local learning was retained.');
        return batch.manifest;
      } });
    await saveMetadata(auth.context, 'sync_replicas', roster(auth.context, remote));
    await this.finish(result, 0); return this.status();
  }
  private async confirm() {
    const auth = await this.authorized(false);
    if (auth.binding) await acknowledge(auth.context, auth.drive, auth.binding);
  }
  private async retireReplica(replica_id: string, confirmed: boolean) {
    return this.lock(() => this.guard(async () => {
      if (!confirmed) throw new Error('Confirm retirement and the required upgrade for older v1 clients.');
      const auth = await this.authorized(); await this.catchUp(auth);
      if (!auth.binding) throw new Error('Connect this library first');
      const view = await this.status();
      if (view.state !== 'synced' || view.pending || view.conflicts) throw new Error('Retirement requires complete catch-up and resolved conflicts.');
      const remote = await readRemote(auth.context, auth.drive, { binding: auth.binding });
      auth.binding = await effectiveBinding(auth.context, remote, auth.binding);
      const caught = await applyRemote(auth.context, remote, { binding: auth.binding });
      if ([caught.waiting, remote.anomalies.length].some(Boolean)) throw new Error('Retirement catch-up did not complete. Local learning was retained.');
      const result = await retire(auth.context, auth.drive, { binding: auth.binding, remote, replica: replica_id, confirmed });
      const visible = await readRemote(auth.context, auth.drive, { binding: result.binding });
      if (visible.membership?.commit_id !== result.member.commit_id || visible.anomalies.length) throw new Error('Membership transition was not completely published. Local learning was retained.');
      await installRetirement(auth.context, result);
      await saveMetadata(auth.context, 'sync_replicas', roster(auth.context, visible));
      await this.confirm(); await this.finish({ applied: 0, waiting: false }, 0); return this.status();
    }));
  }
  private async publishPending(auth: Awaited<ReturnType<CloudSync['authorized']>>) {
      if (!auth.binding) throw new Error('Connect this library first');
      const frozen = await freeze(auth.context, auth.binding); if (frozen) await publish(auth.context, auth.drive, frozen);
      const captured = await readStores(auth.context.db, ['metadata']), progress = metadata<{ operations: number; segments: number }>(captured, 'sync_checkpoint_progress');
      const ready = metadata<Batch>(captured, 'sync_checkpoint_batch');
      if (ready) { if (!bindingMatches(ready.binding, auth.binding)) throw new Error('Checkpoint belongs to another cloud target'); await publishCheckpoint(auth.context, auth.drive, ready); }
      else if (progress && (progress.operations >= 2000 || progress.segments >= 50)) await checkpoint(auth.context, auth.drive, auth.binding);
  }
  private async finish(result: { readonly applied: number; readonly waiting: boolean }, anomalies: number) {
    const view = await this.status(), state = anomalies ? 'quarantined' : result.waiting ? 'waiting_for_complete_batch' : view.pending ? 'pending_upload' : 'synced';
    await this.transition({ state, last_sync_at: new Date().toISOString(), error: anomalies ? 'Some remote objects are damaged. Local learning and pending operations were retained.' : null });
  }
  async action(input: SyncAction): Promise<SyncResponse> {
    const request = syncActionSchema.parse(input);
    if (request.action === 'retire_replica') return { kind: 'status', data: await this.retireReplica(request.replica_id, request.confirmed) };
    if (request.action === 'manual') { await this.manual(); return { kind: 'accepted', data: { started: true } }; }
    if (request.action === 'datasets') return { kind: 'datasets', data: await this.discover() };
    if (request.action === 'connect') return { kind: 'status', data: await this.connect(request.choice, request.folder_id) };
    if (request.action === 'create_dataset') return { kind: 'status', data: await this.connect('new_dataset', null) };
    if (request.action === 'oauth_start') return this.startLogin();
    if (request.action === 'preview') return { kind: 'preview', data: await this.preview(request.folder_id) };
    if (request.action === 'provider') return this.select(request.provider);
    if (request.action === 'disconnect') return this.disconnect();
    return this.localAction(request);
  }
  private async localAction(request: SyncAction): Promise<SyncResponse> {
    const context = await this.context(), snapshot = await exportSnapshot(context);
    if (request.action === 'conflicts') return syncResponseSchema.parse({ kind: 'conflicts', data: (snapshot.sync_learning?.conflicts ?? []).filter((row) => (row as { resolved_by_op: string | null }).resolved_by_op === null).map((row) => (row as { conflict: unknown }).conflict) });
    if (request.action === 'card_history') return syncResponseSchema.parse({ kind: 'card_history', data: (snapshot.sync_learning?.history ?? []).map((row) => row.record as HistoryRecord).filter((row) => row.payload.card_sync_id === request.card_sync_id) });
    if (request.action === 'media_anomalies') return syncResponseSchema.parse({ kind: 'media_anomalies', data: (metadata<{ path: string; error: string }[]>(await readStores(context.db, ['metadata']), 'sync_anomalies') ?? []).map((row) => ({ path: row.path, reason: row.error })) });
    if (request.action === 'resolve') return this.lock(() => this.guard(async () => { const binding = metadata<Binding>(await readStores(context.db, ['metadata']), 'sync_binding');
      if (!binding) throw new Error('Connect this library first'); const operation = await resolveConflict(context, binding, request);
      await this.transition({ state: 'pending_upload', error: null }); return syncResponseSchema.parse({ kind: 'resolution', data: operation }); }));
    throw new Error(`Web synchronization action is unavailable: ${request.action}`);
  }
  private async preview(folder: string | null): Promise<SyncPreview> {
    const context = await this.context(), state = await readState(context.db), local = { vocabulary: state.records.length, grammar: state.grammar.length, categories: state.categories.length, recent_update: null };
    if (!folder) return { local, local_empty: !local.vocabulary && !local.grammar, remote: null };
    const auth = await this.authorized(), found = (await datasets(context, auth.drive)).find((row) => row.folder_id === folder); if (!found) throw new Error('Selected dataset is missing');
    const file = (await auth.drive.find({ parent: folder, name: 'dataset.json' }))[0], info = context.core.bytes<Metadata>(JsonEntry.datasetMetadata, await auth.drive.bytes(file.id));
    const binding: Binding = { provider: auth.provider, account_sub: auth.session.sub, account_email: auth.session.email, dataset_id: info.dataset_id, remote_root_id: folder, name: found.name, epoch: info.epoch };
    const remote = await readRemote(context, auth.drive, { binding }), checkpoint = selectCheckpoint(context, remote), rows = checkpoint?.rows ?? [];
    return { local, local_empty: !local.vocabulary && !local.grammar, remote: { summary: { vocabulary: rows.filter((row) => row.record_type === 'vocabulary').length,
      grammar: rows.filter((row) => row.record_type === 'grammar').length, categories: rows.filter((row) => row.record_type === 'category').length, recent_update: null }, ready: !!checkpoint && !remote.anomalies.length,
      report: { status: remote.anomalies.length ? 'quarantined' : 'up_to_date', applied: 0, published: 0, pending: 0, conflicts: 0, detail: null } } };
  }
  close() { this.listeners.clear(); }
  private async startLogin(): Promise<SyncResponse> {
    const view = await this.status();
    if (!view.default_client_available) throw new Error('The selected cloud provider is unavailable in this deployment.');
    forgetCloudSession(); window.location.assign(`/api/auth/${view.provider}/login`);
    return { kind: 'accepted', data: { started: true } };
  }
  private async select(provider: CloudProvider): Promise<SyncResponse> {
    return this.lock(async () => {
      const context = await this.context(), rows = await readStores(context.db, ['metadata']);
      const binding = metadata<Binding>(rows, 'sync_binding'), draft = metadata<{ binding: Binding }>(rows, 'sync_new_dataset');
      if (binding || draft) throw new Error('Disconnect the current cloud target before switching providers. Learning and pending operations will be kept.');
      if (!(await providerHints()).some((row) => row.provider === provider && row.login_enabled)) throw new Error('The selected cloud provider is unavailable in this deployment.');
      forgetCloudSession(); await saveMetadata(context, 'sync_provider', provider);
      await this.transition({ state: 'disconnected', datasets: [], error: null });
      return { kind: 'status', data: await this.status() };
    });
  }
  private async disconnect(): Promise<SyncResponse> {
    forgetCloudSession();
    return this.lock(async () => {
      const context = await this.context(), state = await readState(context.db);
      await commitWrites(context.db, state.local.revision, [
        ...['sync_binding', 'sync_new_dataset', 'sync_checkpoint_batch', 'sync_checkpoint_progress', 'sync_directory', 'sync_heads', 'sync_anomalies', 'sync_status', 'sync_reconfiguration', 'sync_membership', 'sync_acks', 'sync_replicas', 'sync_durable_checkpoint']
          .map((remove) => ({ store: 'metadata' as const, remove })),
        ...(['sync_batches', 'sync_upload_sessions', 'sync_remote_frontiers', 'sync_applied_ops'] as const).map((store) => ({ store, clear: true })),
      ]);
      await this.transition({ state: 'disconnected', datasets: [], error: null }); context.changed();
      return { kind: 'status', data: await this.status() };
    });
  }
}
function selectedProvider(rows: readonly { key: string; value: unknown }[], binding: Binding | undefined, hints: readonly ProviderHint[]): CloudProvider {
  if (binding) return binding.provider;
  const draft = rows.find((row) => row.key === 'sync_new_dataset');
  if (draft) return (draft.value as { binding: Binding }).binding.provider;
  const provider = rows.find((row) => row.key === 'sync_provider')?.value === 'onedrive' ? 'onedrive' : 'google_drive';
  const enabled = hints.filter((row) => row.login_enabled);
  if (enabled.some((row) => row.provider === provider)) return provider;
  const first = enabled[0] ?? hints[0];
  return first ? first.provider : provider;
}
function connectionFields(binding: Binding | undefined) {
  return { folder_id: binding?.remote_root_id ?? null, folder_name: binding?.name ?? null, account_email: binding?.account_email ?? null };
}
function pendingState(saved: Partial<SyncView> | undefined, pending: number) {
  return saved?.state === 'synced' && pending > 0 ? { state: 'pending_upload' as const } : {};
}
function isolationFields(rows: readonly { key: string; value: unknown }[], error?: string | null): Partial<SyncView> {
  const isolated = rows.find((row) => row.key === 'sync_reconfiguration')?.value as Reconfiguration | undefined;
  return isolated ? { state: 'replica_retired', error: [ `Cloud epoch ${isolated.member.epoch} requires reconfiguration. Local learning and pending edits are retained.`, error ].filter(Boolean).join(' ') } : {};
}
