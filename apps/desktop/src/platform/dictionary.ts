import { z } from 'zod';

export const dictionaryQuery = z.string().min(1).refine((value) =>
  value.trim().length > 0 && new TextEncoder().encode(value).length <= 512 && !/\p{Cc}/u.test(value));

export const dictionaryId = z.string().regex(/^(builtin|builtin-core|builtin-fra-eng|mdx-[1-9]\d*)$/)
  .refine((id) => !id.startsWith('mdx-') || Number(id.slice(4)) < 0xffff_ffff);
export const dictionaryContentHash = z.string().regex(/^[a-f0-9]{64}$/);
export const MAX_DICTIONARIES = 18;
const activeDictionaryId = dictionaryId.refine((id) => id === 'builtin-core' || id.startsWith('mdx-'));
export const dictionaryOrder = z.array(activeDictionaryId).min(1).max(MAX_DICTIONARIES).readonly()
  .refine((ids) => new Set(ids).size === ids.length && ids.includes('builtin-core'));
export const dictionaryCatalog = z.array(z.object({ id: dictionaryId, title: z.string().min(1),
  content_hash: dictionaryContentHash.nullable(), availability: z.enum(['available', 'missing']),
}).strict().readonly()).min(1).max(MAX_DICTIONARIES).readonly()
  .refine((items) => dictionaryOrder.safeParse(items.map((item) => item.id)).success);
export type DictionaryCatalog = z.infer<typeof dictionaryCatalog>;
export const dictionaryRelink = z.discriminatedUnion('status', [
  z.object({ status: z.literal('linked'), catalog: dictionaryCatalog }).strict().readonly(),
  z.object({ status: z.literal('confirmation_required'), dictionary_id: dictionaryId,
    expected_hash: dictionaryContentHash.nullable(), content_hash: dictionaryContentHash }).strict().readonly(),
]);
export type DictionaryRelink = z.infer<typeof dictionaryRelink>;

const coreText = (maximum: number) => z.string().refine((value) => value.trim().length > 0
  && Array.from(value).length <= maximum && !/\p{Cc}/u.test(value));
const coreWebUrl = z.url().refine((value) => /^https?:\/\//.test(value) && !/\s/u.test(value));
const fieldSource = z.object({ title: coreText(20_000), version: coreText(20_000),
  attribution: coreText(20_000), source_url: coreWebUrl, license: coreText(20_000),
  license_url: coreWebUrl, span: coreText(20_000), modification: coreText(20_000),
}).strict().readonly();
export const coreSenseSchema = z.object({
  sense_id: coreText(128), frozen_row: z.number().int().min(1).max(8_609),
  headword: coreText(200), source_headword: coreText(200), pos: z.enum(['AUX', 'NOM', 'VER', 'ADV', 'ADJ', 'ONO', 'INT', 'PRO', 'PRO:per', 'PRE', 'ART:def', 'CON', 'ADJ:num', 'ART:ind', 'DET:ART', 'PRO:ind', 'PRO:int', 'PRO:rel', 'PRO:dem', 'ADJ:ind', 'ADJ:dem', 'ADJ:pos', 'ADJ:int', 'PRO:pos']),
  usage: coreText(20_000), definition_fr: coreText(20_000), ipa: coreText(200),
  meaning_en: coreText(20_000), meaning_zh: coreText(20_000),
  gender: z.enum(['m', 'f', 'mf']).nullable().optional(),
  field_sources: z.object({ definition_fr: fieldSource, ipa: fieldSource,
    meaning_en: fieldSource, meaning_zh: fieldSource, gender: fieldSource.nullable().optional() }).strict().readonly(),
}).strict().refine((sense) => (!sense.gender || sense.pos === 'NOM')
  && !!sense.gender === !!sense.field_sources.gender).readonly();
export type CoreSense = z.infer<typeof coreSenseSchema>;

export const coreContentSchema = z.object({ sense_id: coreText(128),
  level: z.object({ value: z.enum(['A1', 'A2', 'B1', 'B2', 'C1', 'C2']), source: fieldSource }).strict().readonly().nullable(),
  examples: z.array(z.object({ fr: coreText(200), zh: coreText(1000).nullable(), en: coreText(1000).nullable(),
    source: fieldSource }).strict().readonly()).max(3).readonly(),
  review_status: z.literal('checked'),
}).strict().readonly();
export type CoreContent = z.infer<typeof coreContentSchema>;

export interface DictionarySense {
  readonly translations: readonly string[];
  readonly definitions: readonly string[];
  readonly senses: readonly DictionarySense[];
}

const senseSchema: z.ZodType<DictionarySense> = z.lazy(() => z.object({
  translations: z.array(z.string()).readonly(),
  definitions: z.array(z.string()).readonly(),
  senses: z.array(senseSchema).readonly(),
}).strict().readonly());

export const dictionarySchema = z.object({
  match_kind: z.enum(['exact', 'approximate']),
  approximate_candidates: z.array(dictionaryQuery).max(200).readonly(),
  dictionary_id: dictionaryId.optional(),
  source: z.object({
    title: z.string().min(1), version: z.string().min(1), attribution: z.string().min(1).nullable(),
    license: z.string().min(1).nullable(), source_url: z.url().nullable(), license_url: z.url().nullable(),
  }).strict().readonly(),
  sha256: z.string().regex(/^[a-f0-9]{64}$/),
  core_content: z.array(coreContentSchema).max(200).readonly().optional(),
  entries: z.array(z.object({
    ordinal: z.number().int().positive(), key: z.string().min(1),
    pronunciations: z.array(z.string()).readonly(), grammar: z.array(z.string()).readonly(),
    senses: z.array(senseSchema).readonly(),
    core_senses: z.array(coreSenseSchema).readonly().optional(),
    html: z.string().optional(),
  }).strict().readonly()).readonly(),
  warnings: z.array(z.object({ dictionary_id: dictionaryId, code: z.string(), message: z.string() }).strict().readonly()).readonly().optional(),
}).strict().readonly();

const errorSchema = z.object({
  code: z.enum(['missing', 'corrupt', 'query_failed', 'invalid_query', 'unsupported', 'limit']), message: z.string(),
}).strict().readonly();

export type DictionaryLookup = z.infer<typeof dictionarySchema>;
export type DictionaryLookupMode = 'exact-only' | 'exact-then-approximate';
export type DictionaryFailure = z.infer<typeof errorSchema>;

export function dictionaryFailure(error: unknown): DictionaryFailure {
  const parsed = errorSchema.safeParse(error);
  if (parsed.success) return parsed.data;
  return { code: 'query_failed', message: error instanceof Error ? error.message : String(error) };
}
