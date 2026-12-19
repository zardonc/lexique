import { z } from 'zod';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { Locale } from '../content';

export const translationPreferencesSchema = z.object({
  active_provider: z.enum(['disabled', 'google', 'microsoft', 'deepl', 'openai_compatible']),
  source_language: z.enum(['auto', 'fr', 'zh-CN', 'en']),
  target_language: z.enum(['fr', 'zh-CN', 'en']),
  deepl: z.object({ tier: z.enum(['free', 'pro']) }).strict().readonly(),
  openai_compatible: z.object({
    base_url: z.string().max(512),
    model: z.string().max(256),
    profile_id: z.string().max(64).optional(),
    model_override: z.string().max(256).optional(),
  }).strict().readonly(),
}).strict().readonly();

export const translationSettingsSchema = z.object({
  preferences: translationPreferencesSchema,
  keys: z.object({ deepl: z.enum(['missing', 'configured', 'unreadable']), openai_compatible: z.enum(['missing', 'configured', 'unreadable']) }).strict().readonly(),
}).strict().readonly();

export const translationResultSchema = z.object({ text: z.string(), source: z.enum(['auto', 'fr', 'zh-CN', 'en']), target: z.enum(['fr', 'zh-CN', 'en']) }).strict().readonly();
export type TranslationPreferences = z.infer<typeof translationPreferencesSchema>;
export type TranslationSettings = z.infer<typeof translationSettingsSchema>;
export type TranslationResult = z.infer<typeof translationResultSchema>;
const translationDeltaSchema = z.object({ id: z.string().max(128), kind: z.literal('delta'), text: z.string(), source: z.enum(['auto', 'fr', 'zh-CN', 'en']), target: z.enum(['fr', 'zh-CN', 'en']) }).strict().readonly();
const translationProgressSchema = z.union([translationDeltaSchema, z.object({ id: z.string().max(128), kind: z.enum(['started', 'completed', 'failed']) }).strict()]);
type Replacement = { readonly provider: 'deepl' | 'openai_compatible'; readonly key: string };
const providerSchema = z.enum(['deepl', 'openai_compatible']);
const keySchema = z.string().min(1).max(4096).refine((value) => !/\p{Cc}/u.test(value));
const replacementSchema = z.object({ provider: providerSchema, key: keySchema }).strict().readonly();
const idSchema = z.string().min(1).max(128).refine((value) => !/\p{Cc}/u.test(value));
const textSchema = z.string().refine((value) => !!value.trim() && Array.from(value).length <= 5000 && !Array.from(value).some((char) => /\p{Cc}/u.test(char) && !['\n', '\r', '\t'].includes(char)));

function parseRequest<T>(schema: z.ZodType<T>, value: unknown): T {
  const parsed = schema.safeParse(value);
  if (!parsed.success) throw new Error('invalid_request');
  return parsed.data;
}

const keyStateSchema = z.enum(['missing', 'configured', 'unreadable']);
export const aiProviderProtocolSchema = z.enum(['openai_compatible']);
const aiProviderProfileBase = z.object({
  id: z.string().min(1).max(64).refine((v) => /^[a-zA-Z0-9_-]+$/.test(v)),
  name: z.string().min(1).max(128).refine((v) => !/\p{Cc}/u.test(v)),
  protocol: aiProviderProtocolSchema,
  base_url: z.string().max(512).refine((v) => !/\p{Cc}/u.test(v)),
  default_model: z.string().max(256).refine((v) => !/\p{Cc}/u.test(v)),
}).strict();
export const aiProviderProfileSchema = aiProviderProfileBase.readonly();
export const aiProviderProfileViewSchema = aiProviderProfileBase.extend({
  api_key_state: keyStateSchema,
}).strict().readonly();
export const aiProviderConfigSchema = z.object({
  profiles: z.array(aiProviderProfileSchema).max(32).readonly(),
}).strict().readonly();
export const aiProviderSettingsSchema = z.object({
  profiles: z.array(aiProviderProfileViewSchema).max(32).readonly(),
}).strict().readonly();
export type AiProviderProfile = z.infer<typeof aiProviderProfileSchema>;
export type AiProviderProfileView = z.infer<typeof aiProviderProfileViewSchema>;
export type AiProviderConfig = z.infer<typeof aiProviderConfigSchema>;
export type AiProviderSettings = z.infer<typeof aiProviderSettingsSchema>;
const aiProfileIdSchema = z.string().min(1).max(64).refine((v) => /^[a-zA-Z0-9_-]+$/.test(v));
const aiKeyReplacementSchema = z.object({ profile_id: aiProfileIdSchema, key: keySchema }).strict().readonly();
export type AiKeyReplacement = z.infer<typeof aiKeyReplacementSchema>;

export const translationRuntime = {
  async aiProviderSettings(config?: AiProviderConfig, replacement?: AiKeyReplacement): Promise<AiProviderSettings | null> {
    if (!isTauri()) return null;
    return aiProviderSettingsSchema.parse(await invoke('ai_provider_settings', {
      config: config ? parseRequest(aiProviderConfigSchema, config) : null,
      replacement: replacement ? parseRequest(aiKeyReplacementSchema, replacement) : null,
    }));
  },
  async aiProviderDeleteProfile(profileId: string): Promise<AiProviderSettings | null> {
    if (!isTauri()) return null;
    return aiProviderSettingsSchema.parse(await invoke('ai_provider_delete_profile', {
      profileId: parseRequest(aiProfileIdSchema, profileId),
    }));
  },
  async aiProviderClearKey(profileId: string) {
    if (!isTauri()) throw new Error('AI provider settings are available in the desktop app only');
    await invoke('ai_provider_clear_key', { profileId: parseRequest(aiProfileIdSchema, profileId) });
  },
  async aiProviderTestText(profile: AiProviderProfile, replacementKey?: string) {
    if (!isTauri()) throw new Error('AI provider settings are available in the desktop app only');
    return z.object({ host: z.string(), elapsed_ms: z.number().nonnegative() }).strict().readonly().parse(await invoke('ai_provider_test_text', {
      profile: parseRequest(aiProviderProfileSchema, profile),
      replacementKey: replacementKey ? parseRequest(keySchema, replacementKey) : null,
    }));
  },
  async translationSettings(locale: Locale, preferences?: TranslationPreferences, replacement?: Replacement): Promise<TranslationSettings | null> {
    if (!isTauri()) return null;
    return translationSettingsSchema.parse(await invoke('translation_settings', { locale, preferences: preferences ? parseRequest(translationPreferencesSchema, preferences) : null, replacement: replacement ? parseRequest(replacementSchema, replacement) : null }));
  },
  async translationClearKey(provider: Replacement['provider']) {
    if (!isTauri()) throw new Error('Translation services are available in the desktop app only');
    await invoke('translation_clear_key', { provider: parseRequest(providerSchema, provider) });
  },
  async translate(id: string, text: string, locale: Locale): Promise<TranslationResult> {
    if (!isTauri()) throw new Error('Translation is available in the desktop app only');
    return translationResultSchema.parse(await invoke('translation_execute', { id: parseRequest(idSchema, id), text: parseRequest(textSchema, text), locale }));
  },
  async cancelTranslation(id: string) { if (isTauri()) await invoke('translation_cancel', { id: parseRequest(idSchema, id) }); },
  async listenTranslation(callback: (value: z.infer<typeof translationDeltaSchema>) => void) {
    if (!isTauri()) return () => {};
    return listen('translation-progress', (event) => { const value = translationProgressSchema.parse(event.payload); if (value.kind === 'delta') callback(value); });
  },
  async testTranslationConnection(preferences: TranslationPreferences, replacement?: Replacement) {
    if (!isTauri()) throw new Error('Translation services are available in the desktop app only');
    return z.object({ host: z.string(), elapsed_ms: z.number().nonnegative() }).strict().readonly().parse(await invoke('translation_test_connection', { preferences: parseRequest(translationPreferencesSchema, preferences), replacement: replacement ? parseRequest(replacementSchema, replacement) : null }));
  },
};
