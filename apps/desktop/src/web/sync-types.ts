import type { z } from 'zod';
import type { syncConflictSchema, syncEntity, syncCardHistorySchema } from '../platform/sync-protocol';
import type { Oplog } from './state';
export type Entity = z.infer<typeof syncEntity>;
export type Conflict = z.infer<typeof syncConflictSchema>;
export type HistoryRecord = z.infer<typeof syncCardHistorySchema>;
export interface OperationRecord extends Oplog { readonly protocol_version: number; readonly dataset_id: string; readonly epoch: number;
  readonly replica_id: string; readonly tx_group_id: string; readonly entity: Entity | null; readonly created_at: string;
  readonly operation: { readonly op_type: string; readonly payload: Record<string, unknown> } }
export type CloudProvider = 'google_drive' | 'onedrive';
export interface Binding { readonly provider: CloudProvider; readonly account_sub: string; readonly account_email: string;
  readonly dataset_id: string; readonly remote_root_id: string; readonly name: string; readonly epoch: number }
export interface Descriptor { readonly role: 'oplog' | 'snapshot'; readonly path: string; readonly sha256: string;
  readonly bytes: number; readonly record_count: number; readonly start_seq: string | null; readonly end_seq: string | null }
export interface Manifest { readonly protocol_version: 1 | 2; readonly dataset_id: string; readonly epoch: number; readonly commit_id: string;
  readonly commit_type: 'oplog_batch' | 'checkpoint'; readonly replica_id: string; readonly created_at: string;
  readonly parent_commit_ids: readonly string[]; readonly covered_frontier: Readonly<Record<string, string>>;
  readonly objects: readonly Descriptor[]; readonly superseded_by: null }
export interface WireRecord { readonly record_type: string; readonly payload: Record<string, unknown> | string }
export interface ReplicaAck { readonly protocol_version: number; readonly dataset_id: string; readonly epoch: number; readonly replica_id: string;
  readonly ack_id: string; readonly checkpoint_id: string; readonly covered_frontier: Readonly<Record<string, string>>; readonly platform: 'windows' | 'macos' | 'web';
  readonly first_sync_at: string; readonly last_sync_at: string }
export interface MembershipTransition { readonly protocol_version: 2; readonly dataset_id: string; readonly epoch: number; readonly commit_id: string;
  readonly previous_epoch: number; readonly parent_transition_id: string | null; readonly previous_frontier: Readonly<Record<string, string>>;
  readonly active_replicas: readonly string[]; readonly retired_replicas: readonly string[]; readonly checkpoint: Manifest }
export interface Batch { readonly key: string; readonly binding: Binding; readonly manifest: Manifest;
  readonly objects: readonly { readonly path: string; readonly text: string }[]; readonly op_ids: readonly string[];
  readonly checkpoint_progress?: { readonly operations: number; readonly segments: number } }
export interface DriveFile { readonly id: string; readonly name: string; readonly description?: string; readonly mimeType: string; readonly parents: readonly string[];
  readonly appProperties?: Readonly<Record<string, string>>; readonly trashed?: boolean; readonly modifiedTime?: string }
export interface Directory { readonly files: readonly DriveFile[]; readonly cursor: string }
export const jsonl = (rows: readonly unknown[]) => rows.map((row) => JSON.stringify(row)).join('\n') + '\n';
export async function sha256(bytes: Uint8Array) {
  const digest = await crypto.subtle.digest('SHA-256', new Uint8Array(bytes));
  return Array.from(new Uint8Array(digest), (value) => value.toString(16).padStart(2, '0')).join('');
}
