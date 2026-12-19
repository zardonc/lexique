import { expect, test } from '@playwright/test';
import {
  isLoopbackBaseUrl,
  ocrEngineInfoSchema,
  ocrPreferencesSchema,
  ocrRecognizeRequestSchema,
  ocrRecognizeResponseSchema,
  ocrRuntime,
  ocrStreamEventSchema,
  ocrTestAiVisionRequestSchema,
  ocrTestAiVisionResultSchema,
  parseOcrError,
  postprocessWebWorkerText,
  resolveWebWorkerPsm,
  tencentCredentialStatusSchema,
  tencentCredentialUpdateSchema,
  tencentTestResultSchema,
} from '../src/platform/ocr';

const validPreferences = {
  active_engine: 'web_worker',
  auto_fallback_to_local: false,
  merge_line_breaks: false,
  web_worker: {
    languages: 'fra+eng',
    upscale_small_images: true,
    auto_invert_dark: true,
    adaptive_threshold: false,
    psm_mode: 'auto',
    idle_timeout_minutes: 10,
  },
  apple_vision: {
    recognition_level: 'accurate',
    uses_language_correction: true,
    automatically_detects_language: true,
    recognition_languages: ['fr-FR', 'en-US', 'zh-Hans'],
  },
  onnx_local: {
    tier: 'mobile',
    language_pack: 'latin',
    threads: 0,
    idle_timeout_minutes: 10,
    execution_provider: 'cpu',
    active_runtime_version: null,
    active_pack_versions: {},
  },
  tencent_cloud: {
    action: 'general_basic',
    region: 'ap-guangzhou',
    language: 'auto',
    timeout_seconds: 15,
  },
  ai_vision: {
    profile_id: null,
    model_override: '',
    preset: 'plain_text',
    custom_prompt: '',
    max_image_side: 2048,
    jpeg_quality: 85,
    stream: true,
    timeout_seconds: 30,
  },
};

test('OCR Zod schemas validate Rust IPC payloads and reject unknown fields', () => {
  expect(ocrPreferencesSchema.parse(validPreferences).web_worker.languages).toBe('fra+eng');
  expect(ocrPreferencesSchema.safeParse({ ...validPreferences, extra: true }).success).toBe(false);
  expect(ocrEngineInfoSchema.parse({
    engine_id: 'web_worker', supported: true, status: 'ready', reason: null,
  }).status).toBe('ready');
  expect(ocrEngineInfoSchema.parse({
    engine_id: 'apple_vision', supported: true, status: 'ready', reason: null,
    supports_auto_language_detection: true,
  }).supports_auto_language_detection).toBe(true);
  expect(ocrRecognizeResponseSchema.parse({
    kind: 'web_worker_payload', request_id: 3,
    image: { width: 100, height: 40, data_url: 'data:image/png;base64,AAAA' },
    fallback_from: { engine_id: 'onnx_local', error_code: 'model_missing' },
  }).kind).toBe('web_worker_payload');
  expect(ocrRecognizeResponseSchema.parse({
    kind: 'result', request_id: 4, text: 'Bonjour', engine_id: 'apple_vision',
    elapsed_ms: 82, confidence: 95.5, truncated: false,
    fallback_from: { engine_id: 'tencent_cloud', error_code: 'network_error' },
  }).kind).toBe('result');
});

test('parseOcrError extracts structured error codes and handles plain errors', () => {
  expect(parseOcrError({ code: 'model_missing', message: 'Install pack' })).toEqual({
    code: 'model_missing', message: 'Install pack',
  });
  expect(parseOcrError(JSON.stringify({ code: 'auth_failed', message: 'Bad key' }))).toEqual({
    code: 'auth_failed', message: 'Bad key',
  });
  expect(parseOcrError(new Error('unexpected failure'))).toEqual({
    code: 'invalid_response', message: 'unexpected failure',
  });
});

test('resolveWebWorkerPsm chooses PSM 6/7 for manual and auto modes', () => {
  expect(resolveWebWorkerPsm('block', 600, 40)).toBe('6');
  expect(resolveWebWorkerPsm('single_line', 300, 300)).toBe('7');
  expect(resolveWebWorkerPsm('auto', 500, 50)).toBe('7');
  expect(resolveWebWorkerPsm('auto', 948, 159)).toBe('6');
  expect(resolveWebWorkerPsm('auto', 120, 50)).toBe('6');
});

test('postprocessWebWorkerText normalizes line breaks, merges paragraphs optionally, and enforces 5000-char limit', () => {
  expect(postprocessWebWorkerText('  Bonjour\r\nle monde\r\n\r\nDeuxième  \n', false)).toEqual({
    text: 'Bonjour\nle monde\n\nDeuxième', truncated: false,
  });
  expect(postprocessWebWorkerText('Bonjour\r\nle monde\n\nDeuxième\nparagraphe', true)).toEqual({
    text: 'Bonjour le monde\n\nDeuxième paragraphe', truncated: false,
  });
  const long = postprocessWebWorkerText('é'.repeat(5010), false);
  expect(long.truncated).toBe(true);
  expect(Array.from(long.text).length).toBe(5000);
});

test('ocrRuntime returns null in non-Tauri preview instead of simulating native success', async () => {
  expect(await ocrRuntime.ocrSettings()).toBeNull();
  expect(await ocrRuntime.ocrAvailableEngines()).toBeNull();
  expect(await ocrRuntime.ocrRecognize({ request_id: 1 })).toBeNull();
  expect(await ocrRuntime.ocrTencentCredentials()).toBeNull();
  expect(await ocrRuntime.ocrTencentClearCredentials()).toBeNull();
  await expect(ocrRuntime.ocrTestTencentCloud(ocrPreferencesSchema.parse(validPreferences).tencent_cloud)).rejects.toThrow(/desktop app only/i);
  await expect(ocrRuntime.ocrOpenScreenRecordingSettings()).rejects.toThrow(/macOS/);
  await expect(ocrRuntime.ocrTestAiVision({ profile_id: 'local-ollama' })).rejects.toThrow(/desktop app only/i);
});

test('Tencent Cloud OCR Zod schemas validate credential status, updates, and test results strictly', () => {
  expect(tencentCredentialStatusSchema.parse({ state: 'configured' }).state).toBe('configured');
  expect(tencentCredentialStatusSchema.safeParse({ state: 'configured', secret_key: 'leak' }).success).toBe(false);
  expect(tencentCredentialUpdateSchema.parse({ secret_id: 'AKID123', secret_key: 'KEY456' }).secret_id).toBe('AKID123');
  expect(tencentCredentialUpdateSchema.safeParse({ secret_id: '', secret_key: 'KEY456' }).success).toBe(false);
  expect(tencentTestResultSchema.parse({
    host: 'ocr.tencentcloudapi.com', elapsed_ms: 95, detected_text: 'OK',
  }).detected_text).toBe('OK');
});

test('AI Vision OCR schemas and loopback privacy classifier validate contracts', () => {
  expect(ocrRecognizeRequestSchema.parse({
    request_id: 2, engine_id: 'ai_vision', ai_vision_preset: 'structured_markdown',
  }).ai_vision_preset).toBe('structured_markdown');
  expect(ocrStreamEventSchema.parse({
    request_id: 2, engine_id: 'ai_vision', delta: '# Titre', truncated: false,
  }).delta).toBe('# Titre');
  expect(ocrTestAiVisionRequestSchema.parse({
    profile_id: 'local_ollama', model_override: 'qwen2.5-vl', timeout_seconds: 30,
  }).profile_id).toBe('local_ollama');
  expect(ocrTestAiVisionResultSchema.parse({
    host: '127.0.0.1', model: 'qwen2.5-vl', text: 'OK', elapsed_ms: 85,
  }).text).toBe('OK');

  expect(isLoopbackBaseUrl('http://localhost:11434/v1')).toBe(true);
  expect(isLoopbackBaseUrl('http://127.0.0.1:8000/v1')).toBe(true);
  expect(isLoopbackBaseUrl('http://[::1]:8000/v1')).toBe(true);
  expect(isLoopbackBaseUrl('https://api.openai.com/v1')).toBe(false);
  expect(isLoopbackBaseUrl('https://openrouter.ai/api/v1')).toBe(false);
});
