import { z } from 'zod';
import { saveRequestSchema, saveResultSchema } from '../platform/vocabulary';
import { grammarSaveRequestSchema, grammarCardRequestSchema, grammarSaveResultSchema } from '../platform/notes';
import { reviewSettingsSchema } from '../platform/review-data';
import { reviewScopeSchema } from '../platform/review-scope';

const entrySchema = z.object({ key: z.string() }).passthrough();
const counter = z.number().int().nonnegative().safe();
const stateSchema = z.object({ key: z.literal('state'), revision: counter, records: counter, cards: counter, categories: counter,
  cleanup_pending: z.boolean().optional(), rating_order: counter.optional(), undo_blocked: z.boolean().optional() }).strict().readonly();
const saveSchema = z.object({ key: z.string(), request: saveRequestSchema, result: saveResultSchema }).strict().readonly();
const grammarSaveSchema = z.object({ key: z.string(), request: z.union([grammarSaveRequestSchema, grammarCardRequestSchema]),
  result: grammarSaveResultSchema }).strict().readonly();
const exchangeSchema = z.object({ key: z.string(), record_id: z.number().int().positive().safe(), exchange_id: z.string().min(1) }).strict().readonly();

function parse<T>(schema: z.ZodType<T>, value: unknown, key: string): T {
  try { return schema.parse(value); }
  catch (cause) { throw new Error(`Invalid local metadata: ${key}`, { cause }); }
}

function pauseIdentity(key: string) {
  const suffix = parse(z.string().regex(/^[1-9][0-9]*$/u), key.slice(6), key);
  return parse(z.number().int().positive().safe(), Number(suffix), key);
}

/** Metadata is read from IndexedDB before it enters replay or learning rules. */
export function readMetadata(values: readonly unknown[]) {
  const rows = z.array(entrySchema).parse(values);
  const settings = rows.find((row) => row.key === 'review_settings');
  const scope = rows.find((row) => row.key === 'review_scope');
  const autoEnroll = rows.find((row) => row.key === 'review_auto_enroll');
  const local = rows.find((row) => row.key === 'state');
  const paused = rows.filter((row) => row.key.startsWith('pause:')).map((row) => ({
    id: pauseIdentity(row.key), paused: parse(z.boolean(), row.value, row.key) }));
  return { rows,
    local: local ? parse(stateSchema, local, local.key) : undefined,
    saves: rows.filter((row) => row.key.startsWith('save:')).map((row) => parse(saveSchema, row, row.key)),
    grammarSaves: rows.filter((row) => row.key.startsWith('grammar-save:')).map((row) => parse(grammarSaveSchema, row, row.key)),
    grammarExchanges: rows.filter((row) => row.key.startsWith('grammar-exchange:')).map((row) => parse(exchangeSchema, row, row.key)),
    settings: settings ? parse(reviewSettingsSchema, settings.value, settings.key)
      : { retention_percent: 80, new_limit: 20, review_limit: 200, new_cards_ignore_review_limit: false },
    scope: scope ? parse(reviewScopeSchema, scope.value, scope.key) : { kind: 'all' as const },
    autoEnroll: autoEnroll ? parse(z.boolean(), autoEnroll.value, autoEnroll.key) : false,
    paused: paused.filter((row) => row.paused).map((row) => row.id) };
}
