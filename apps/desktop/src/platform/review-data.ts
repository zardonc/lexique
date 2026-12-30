import { z } from 'zod';

export const ratingSchema = z.enum(['again', 'hard', 'good', 'easy']);
export const rateRequestSchema = z.object({ operation: z.string().min(1).max(128), card_id: z.number().int().positive().safe(),
  expected_revision: z.number().int().nonnegative().safe(), rating: ratingSchema, timezone: z.string().min(1).max(128) }).strict();
export const reviewSettingsSchema = z.object({ retention_percent: z.number().int().min(70).max(99),
  new_limit: z.number().int().min(0).max(1_000_000), review_limit: z.number().int().min(0).max(1_000_000),
  new_cards_ignore_review_limit: z.boolean() }).strict().readonly();
export class RatingRejected extends Error {
  constructor(readonly code: 'clock' | 'due' | 'quota' | 'deferred' | 'paused' | 'scope' | 'conflict' | 'invalid', detail: string) { super(detail); }
}
export class UndoRejected extends Error {}
export class AudioGenerationFailed extends Error {}
