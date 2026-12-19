import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { z } from 'zod';
import { ocrModelRuntime } from './ocr-models';
import { ocrImageSchema, selectionText } from './selection';
import { errorMessage } from './vocabulary';

export * from './ocr-models';

const requestIdSchema = z.number().int().positive().safe();

export const ocrEngineIdSchema = z.enum(['web_worker', 'apple_vision', 'onnx_local', 'tencent_cloud', 'ai_vision']);
export type OcrEngineId = z.infer<typeof ocrEngineIdSchema>;

export const webWorkerLanguageSchema = z.enum(['fra', 'eng', 'fra+eng']);
export type WebWorkerLanguage = z.infer<typeof webWorkerLanguageSchema>;

export const webWorkerPsmModeSchema = z.enum(['auto', 'block', 'single_line']);
export type WebWorkerPsmMode = z.infer<typeof webWorkerPsmModeSchema>;

export const webWorkerOcrPreferencesSchema = z.object({
  languages: webWorkerLanguageSchema,
  upscale_small_images: z.boolean(),
  auto_invert_dark: z.boolean(),
  adaptive_threshold: z.boolean(),
  psm_mode: webWorkerPsmModeSchema,
  idle_timeout_minutes: z.number().int().min(1).max(120),
}).strict().readonly();

export const appleVisionOcrPreferencesSchema = z.object({
  recognition_level: z.enum(['accurate', 'fast']),
  uses_language_correction: z.boolean(),
  automatically_detects_language: z.boolean(),
  recognition_languages: z.array(z.string().min(1).max(64)).max(32).readonly(),
}).strict().readonly();

export const onnxModelTierSchema = z.enum(['mobile', 'server']);
export type OnnxModelTier = z.infer<typeof onnxModelTierSchema>;

export const onnxLanguagePackSchema = z.enum(['latin', 'ch']);
export type OnnxLanguagePack = z.infer<typeof onnxLanguagePackSchema>;

export const onnxLocalOcrPreferencesSchema = z.object({
  tier: onnxModelTierSchema,
  language_pack: onnxLanguagePackSchema,
  threads: z.number().int().min(0).max(64),
  idle_timeout_minutes: z.number().int().min(1).max(120),
  execution_provider: z.enum(['cpu']),
  active_runtime_version: z.string().max(128).nullable(),
  active_pack_versions: z.record(z.string().max(64), z.string().max(128)),
}).strict().readonly();

export const tencentCloudOcrActionSchema = z.enum(['general_basic', 'general_accurate']);
export type TencentCloudOcrAction = z.infer<typeof tencentCloudOcrActionSchema>;

export const tencentCloudOcrPreferencesSchema = z.object({
  action: tencentCloudOcrActionSchema,
  region: z.string().min(1).max(64),
  language: z.string().min(1).max(32),
  timeout_seconds: z.number().int().min(1).max(120),
}).strict().readonly();
export type TencentCloudOcrPreferences = z.infer<typeof tencentCloudOcrPreferencesSchema>;

export const tencentCredentialStateSchema = z.enum(['configured', 'missing', 'unreadable']);
export type TencentCredentialState = z.infer<typeof tencentCredentialStateSchema>;

export const tencentCredentialStatusSchema = z.object({
  state: tencentCredentialStateSchema,
}).strict().readonly();
export type TencentCredentialStatus = z.infer<typeof tencentCredentialStatusSchema>;

export const tencentCredentialUpdateSchema = z.object({
  secret_id: z.string().min(1).max(256),
  secret_key: z.string().min(1).max(256),
}).strict().readonly();
export type TencentCredentialUpdate = z.infer<typeof tencentCredentialUpdateSchema>;

export const tencentTestResultSchema = z.object({
  host: z.string().min(1).max(256),
  elapsed_ms: z.number().int().nonnegative().safe(),
  detected_text: z.string().max(2000),
}).strict().readonly();
export type TencentTestResult = z.infer<typeof tencentTestResultSchema>;

export const aiVisionOcrPresetSchema = z.enum([
  'plain_text', 'structured_markdown', 'formula_latex', 'table_markdown', 'custom',
]);
export type AiVisionOcrPreset = z.infer<typeof aiVisionOcrPresetSchema>;

export const aiVisionOcrPreferencesSchema = z.object({
  profile_id: z.string().max(128).nullable(),
  model_override: z.string().max(256),
  preset: aiVisionOcrPresetSchema,
  custom_prompt: z.string().max(4000),
  max_image_side: z.number().int().min(256).max(4096),
  jpeg_quality: z.number().int().min(10).max(100),
  stream: z.boolean(),
  timeout_seconds: z.number().int().min(1).max(180),
}).strict().readonly();

export const ocrPreferencesSchema = z.object({
  active_engine: ocrEngineIdSchema,
  auto_fallback_to_local: z.boolean(),
  merge_line_breaks: z.boolean(),
  web_worker: webWorkerOcrPreferencesSchema,
  apple_vision: appleVisionOcrPreferencesSchema,
  onnx_local: onnxLocalOcrPreferencesSchema,
  tencent_cloud: tencentCloudOcrPreferencesSchema,
  ai_vision: aiVisionOcrPreferencesSchema,
}).strict().readonly();
export type OcrPreferences = z.infer<typeof ocrPreferencesSchema>;

export const ocrErrorCodeSchema = z.enum([
  'permission_denied', 'model_missing', 'checksum_mismatch', 'unconfigured',
  'auth_failed', 'quota_or_rate_limited', 'timeout', 'network_error',
  'empty_text', 'invalid_response', 'cancelled',
]);
export type OcrErrorCode = z.infer<typeof ocrErrorCodeSchema>;

export const ocrErrorSchema = z.object({
  code: ocrErrorCodeSchema,
  message: z.string().max(2000),
}).strict().readonly();
export type OcrError = z.infer<typeof ocrErrorSchema>;

export const ocrFallbackInfoSchema = z.object({
  engine_id: ocrEngineIdSchema,
  error_code: ocrErrorCodeSchema,
}).strict().readonly();
export type OcrFallbackInfo = z.infer<typeof ocrFallbackInfoSchema>;

const ocrResultShape = {
  request_id: requestIdSchema,
  text: selectionText,
  engine_id: ocrEngineIdSchema,
  elapsed_ms: z.number().int().nonnegative().safe(),
  confidence: z.number().min(0).max(100).nullable(),
  truncated: z.boolean(),
  fallback_from: ocrFallbackInfoSchema.nullable(),
};

export const ocrResultSchema = z.object(ocrResultShape).strict().readonly();
export type OcrResult = z.infer<typeof ocrResultSchema>;

export const ocrEngineStatusSchema = z.enum(['ready', 'need_download', 'need_config', 'permission_denied']);
export type OcrEngineStatus = z.infer<typeof ocrEngineStatusSchema>;

export const ocrEngineInfoSchema = z.object({
  engine_id: ocrEngineIdSchema,
  supported: z.boolean(),
  status: ocrEngineStatusSchema,
  reason: z.string().max(2000).nullable(),
  supports_auto_language_detection: z.boolean().nullable().optional(),
}).strict().readonly();
export type OcrEngineInfo = z.infer<typeof ocrEngineInfoSchema>;

export const ocrRecognizeRequestSchema = z.object({
  request_id: requestIdSchema,
  engine_id: ocrEngineIdSchema.nullable().optional(),
  ai_vision_preset: aiVisionOcrPresetSchema.nullable().optional(),
  onnx_tier: onnxModelTierSchema.nullable().optional(),
  onnx_language_pack: onnxLanguagePackSchema.nullable().optional(),
}).strict().readonly();
export type OcrRecognizeRequest = z.infer<typeof ocrRecognizeRequestSchema>;

export const ocrStreamEventSchema = z.object({
  request_id: requestIdSchema,
  engine_id: ocrEngineIdSchema,
  delta: z.string().max(5_000),
  truncated: z.boolean(),
}).strict().readonly();
export type OcrStreamEvent = z.infer<typeof ocrStreamEventSchema>;

export const ocrTestAiVisionRequestSchema = z.object({
  profile_id: z.string().min(1).max(64).refine((v) => /^[a-zA-Z0-9_-]+$/.test(v)),
  model_override: z.string().max(256).refine((v) => !/\p{Cc}/u.test(v)).optional(),
  timeout_seconds: z.number().int().min(1).max(180).optional(),
}).strict().readonly();
export type OcrTestAiVisionRequest = z.infer<typeof ocrTestAiVisionRequestSchema>;

export const ocrTestAiVisionResultSchema = z.object({
  host: z.string().min(1).max(256),
  model: z.string().min(1).max(256),
  text: z.string().max(512),
  elapsed_ms: z.number().int().nonnegative().safe(),
}).strict().readonly();
export type OcrTestAiVisionResult = z.infer<typeof ocrTestAiVisionResultSchema>;

export function isLoopbackBaseUrl(baseUrl: string): boolean {
  const idx = baseUrl.indexOf('://');
  if (idx < 0) return false;
  const authority = baseUrl.slice(idx + 3).split('/')[0] ?? '';
  const host = authority.startsWith('[')
    ? `${authority.slice(0, authority.indexOf(']') + 1)}`.toLowerCase()
    : (authority.split(':')[0] ?? '').toLowerCase();
  return host === 'localhost' || host === '127.0.0.1' || host === '[::1]';
}

export const ocrRecognizeResponseSchema = z.discriminatedUnion('kind', [
  z.object({ kind: z.literal('result'), ...ocrResultShape }).strict().readonly(),
  z.object({
    kind: z.literal('web_worker_payload'),
    request_id: requestIdSchema,
    image: ocrImageSchema,
    fallback_from: ocrFallbackInfoSchema.nullable().optional(),
  }).strict().readonly(),
]);
export type OcrRecognizeResponse = z.infer<typeof ocrRecognizeResponseSchema>;

export function parseOcrError(cause: unknown): OcrError {
  const direct = ocrErrorSchema.safeParse(cause);
  if (direct.success) return direct.data;
  if (typeof cause === 'string') {
    try {
      const parsed = ocrErrorSchema.safeParse(JSON.parse(cause));
      if (parsed.success) return parsed.data;
    } catch { /* fallback below */ }
  }
  return { code: 'invalid_response', message: errorMessage(cause).slice(0, 2000) };
}

export function resolveWebWorkerPsm(mode: WebWorkerPsmMode, width: number, height: number): '6' | '7' {
  if (mode === 'block') return '6';
  if (mode === 'single_line') return '7';
  if (height > 0 && height <= 64 && width / height >= 4) return '7';
  return '6';
}

function mergeIsolatedLineBreaks(input: string): string {
  const paragraphs: string[] = [];
  let current: string[] = [];
  for (const line of input.split('\n')) {
    const trimmed = line.trim();
    if (!trimmed) {
      if (current.length) { paragraphs.push(current.join(' ')); current = []; }
    } else current.push(trimmed);
  }
  if (current.length) paragraphs.push(current.join(' '));
  return paragraphs.join('\n\n');
}

export function postprocessWebWorkerText(raw: string, mergeLineBreaks: boolean): { readonly text: string; readonly truncated: boolean } {
  const normalized = raw.replaceAll('\r\n', '\n').replaceAll('\r', '\n').trim();
  const processed = mergeLineBreaks ? mergeIsolatedLineBreaks(normalized) : normalized;
  const chars = Array.from(processed);
  return { text: chars.slice(0, 5_000).join(''), truncated: chars.length > 5_000 };
}

export const ocrRuntime = {
  ...ocrModelRuntime,
  async ocrSettings(update?: OcrPreferences): Promise<OcrPreferences | null> {
    if (!isTauri()) return null;
    const payload = update === undefined ? null : ocrPreferencesSchema.parse(update);
    return ocrPreferencesSchema.parse(await invoke('ocr_settings', { update: payload }));
  },
  async ocrAvailableEngines(): Promise<readonly OcrEngineInfo[] | null> {
    if (!isTauri()) return null;
    return z.array(ocrEngineInfoSchema).max(16).readonly().parse(await invoke('ocr_available_engines'));
  },
  async ocrRecognize(request: OcrRecognizeRequest): Promise<OcrRecognizeResponse | null> {
    if (!isTauri()) return null;
    const valid = ocrRecognizeRequestSchema.parse(request);
    return ocrRecognizeResponseSchema.parse(await invoke('ocr_recognize', {
      request: {
        request_id: valid.request_id,
        engine_id: valid.engine_id ?? null,
        ai_vision_preset: valid.ai_vision_preset ?? null,
        onnx_tier: valid.onnx_tier ?? null,
        onnx_language_pack: valid.onnx_language_pack ?? null,
      },
    }));
  },
  async listenOcrStream(callback: (event: OcrStreamEvent) => void, failed: (cause: unknown) => void): Promise<() => void> {
    if (!isTauri()) return () => {};
    return listen('ocr-stream', (event) => {
      const parsed = ocrStreamEventSchema.safeParse(event.payload);
      if (parsed.success) callback(parsed.data); else failed(parsed.error);
    });
  },
  async ocrTestAiVision(request: OcrTestAiVisionRequest): Promise<OcrTestAiVisionResult> {
    if (!isTauri()) throw new Error('AI Vision OCR testing is available in the desktop app only');
    const valid = ocrTestAiVisionRequestSchema.parse(request);
    return ocrTestAiVisionResultSchema.parse(await invoke('ocr_test_ai_vision', {
      request: {
        profile_id: valid.profile_id,
        model_override: valid.model_override ?? '',
        timeout_seconds: valid.timeout_seconds ?? null,
      },
    }));
  },
  async ocrCancel(requestId?: number): Promise<void> {
    if (!isTauri()) return;
    await invoke('ocr_cancel', { requestId: requestId === undefined ? null : requestIdSchema.parse(requestId) });
  },
  async ocrClearCache(): Promise<void> {
    if (!isTauri()) return;
    await invoke('ocr_clear_cache');
  },
  async ocrTencentCredentials(update?: TencentCredentialUpdate): Promise<TencentCredentialStatus | null> {
    if (!isTauri()) return null;
    const payload = update === undefined ? null : tencentCredentialUpdateSchema.parse(update);
    return tencentCredentialStatusSchema.parse(await invoke('ocr_tencent_credentials', { update: payload }));
  },
  async ocrTencentClearCredentials(): Promise<TencentCredentialStatus | null> {
    if (!isTauri()) return null;
    return tencentCredentialStatusSchema.parse(await invoke('ocr_tencent_clear_credentials'));
  },
  async ocrTestTencentCloud(
    preferences: TencentCloudOcrPreferences,
    credentials?: TencentCredentialUpdate,
  ): Promise<TencentTestResult> {
    if (!isTauri()) throw new Error('Tencent Cloud OCR test is available in the desktop app only');
    const validPrefs = tencentCloudOcrPreferencesSchema.parse(preferences);
    const validCreds = credentials === undefined ? null : tencentCredentialUpdateSchema.parse(credentials);
    return tencentTestResultSchema.parse(await invoke('ocr_test_tencent_cloud', {
      preferences: validPrefs, credentials: validCreds,
    }));
  },
  async ocrOpenScreenRecordingSettings(): Promise<void> {
    if (!isTauri()) throw new Error('Screen Recording settings are available in the desktop app on macOS');
    await invoke('ocr_open_screen_recording_settings');
  },
};
