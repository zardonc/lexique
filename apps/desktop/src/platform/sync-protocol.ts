import { z } from 'zod';
import { coreSenseSchema } from './dictionary';

export const syncIdentity = z.string().regex(/^[a-f0-9]{32}$/);
export const syncIdentifier = z.string().min(1).max(128).regex(/^[A-Za-z0-9_.:-]+$/);
export const syncCounter = z.string().refine((value) => /^(0|[1-9][0-9]*)$/.test(value) && BigInt(value) <= 18446744073709551615n);
export const syncTimestamp = z.string().refine((value) => /^(0|-?[1-9][0-9]*)$/.test(value) && BigInt(value) >= -9223372036854775808n && BigInt(value) <= 9223372036854775807n);
export const syncIso = z.iso.datetime({ offset: true });
const uint = z.number().int().min(0).max(4294967295);
const finiteF32 = z.number().finite().refine((value) => Number.isFinite(Math.fround(value)));
const entityKind = z.enum(['vocabulary', 'grammar', 'category', 'card']);
export const syncEntity = z.object({ entity_kind: entityKind, sync_id: z.string(), generation: syncCounter.refine((value) => value !== '0'), parent_op_id: z.string().min(1).nullable() }).strict().readonly()
  .refine((entity) => entity.entity_kind === 'grammar' ? /^[A-Za-z0-9-]+$/.test(entity.sync_id) : syncIdentity.safeParse(entity.sync_id).success);
const reference = z.object({ dictionary_id: z.string().nullable(), dictionary: z.string(), lookup_key: z.string(), version: z.string(),
  attribution: z.string().nullable(), license: z.string().nullable(), source_url: z.string().nullable(), license_url: z.string().nullable(), sha256: z.string().regex(/^[a-f0-9]{64}$/) }).strict().readonly();
export const syncExample = z.object({ fr: z.string(), zh: z.string(), sense: uint.nullable(), source: reference.nullable() }).strict().readonly();
export const syncVocabulary = z.object({ headword: z.string(), reference: reference.nullable(),
  digest: z.array(z.object({ pronunciations: z.array(z.string()).readonly(), grammar: z.array(z.string()).readonly(), translation: z.string().nullable(), core: coreSenseSchema.nullable() }).strict().readonly()).readonly(),
  import_source: z.object({ filename: z.string(), format: z.enum(['csv', 'markdown', 'zip']) }).strict().readonly().nullable(),
  notes: z.string(), example_fr: z.string(), example_zh: z.string(), example_source: reference.nullable(), example_sense: uint.nullable(),
  more_examples: z.array(syncExample).readonly(), created_at: syncTimestamp, updated_at: syncTimestamp }).strict().readonly();
const grammar = z.object({ title: z.string(), body: z.string(), created_at: syncTimestamp, updated_at: syncTimestamp }).strict().readonly();
const grammarCard = z.object({ card_sync_id: syncIdentity, question: z.string(), answer: z.string() }).strict().readonly();
export const syncCardState = z.object({ phase: z.enum(['new', 'learning_first', 'learning_last', 'review', 'relearning']),
  memory: z.object({ stability: finiteF32, difficulty: finiteF32 }).strict().readonly().nullable(), last_review_at: syncTimestamp.nullable(), due_at: syncTimestamp.nullable() }).strict().readonly();
const category = z.object({ name: z.string(), name_key: z.string() }).strict().readonly();
export const conflictValueSchema = z.discriminatedUnion('kind', [
  z.object({ kind: z.literal('vocabulary'), value: syncVocabulary }).strict().readonly(),
  z.object({ kind: z.literal('grammar'), value: grammar }).strict().readonly(),
  z.object({ kind: z.literal('grammar_card'), value: grammarCard }).strict().readonly(),
  z.object({ kind: z.literal('card_progress'), value: syncCardState }).strict().readonly(),
  z.object({ kind: z.literal('category'), value: category }).strict().readonly(),
  z.object({ kind: z.literal('deleted'), value: entityKind }).strict().readonly(),
]);
const branch = z.object({ op_ids: z.array(z.string().min(1)).min(1).readonly(), value: conflictValueSchema }).strict().readonly();
export const syncConflictSchema = z.object({ conflict_id: syncIdentifier, conflict_kind: z.enum(['note_content', 'headword_merge', 'card_progress', 'category_rename']),
  entity: syncEntity, base: conflictValueSchema.nullable(), branch_a: branch, branch_b: branch }).strict().readonly();
const scheduled = z.object({ card: syncCardState, elapsed_days: uint, step_seconds: uint.nullable(), interval_days: uint.nullable(),
  model: z.object({ version: z.string(), parameters: z.array(finiteF32).readonly() }).strict().readonly(), retention_percent: z.number().int().min(0).max(255), timezone_database: z.string() }).strict().readonly();
const rating = z.object({ rating: z.enum(['again', 'hard', 'good', 'easy']), reviewed_at: syncTimestamp, timezone: z.string(), learning_day: z.string(), quota: z.enum(['new', 'review', 'none']), before_state: syncCardState, result: scheduled }).strict().readonly();
const undo = z.object({ rating_op_id: z.string().min(1), restored_state: syncCardState, undone_at: syncTimestamp }).strict().readonly();
const historyFields = { op_id: z.string().min(1), replica_id: syncIdentity, seq: syncCounter, card_sync_id: syncIdentity, parent_op_id: z.string().min(1).nullable(), active: z.boolean() };
export const syncCardHistorySchema = z.discriminatedUnion('record_type', [
  z.object({ record_type: z.literal('rating'), payload: z.object({ ...historyFields, rating }).strict().readonly() }).strict().readonly(),
  z.object({ record_type: z.literal('undo'), payload: z.object({ ...historyFields, undo }).strict().readonly() }).strict().readonly(),
]);
export const syncResolutionSchema = z.object({ protocol_version: z.literal(1), dataset_id: syncIdentity, epoch: uint.min(1), replica_id: syncIdentity,
  seq: syncCounter.refine((value) => value !== '0'), op_id: z.string().min(1), tx_group_id: z.string().min(1), entity: syncEntity.nullable(), created_at: syncIso,
  operation: z.object({ op_type: z.literal('conflict.resolve'), payload: z.object({ conflict_id: syncIdentifier,
    branch_a_op_ids: z.array(z.string().min(1)).readonly(), branch_b_op_ids: z.array(z.string().min(1)).readonly(), result: conflictValueSchema, selected_branch: z.string().optional() }).strict().readonly() }).strict().readonly() }).strict().readonly();
export type SyncConflict = z.infer<typeof syncConflictSchema>;
export type ConflictValue = z.infer<typeof conflictValueSchema>;
export type SyncCardHistory = z.infer<typeof syncCardHistorySchema>;
