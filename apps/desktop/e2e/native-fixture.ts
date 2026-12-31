import type { Page } from '@playwright/test';

export const dictionary = {
  dictionary_id: 'builtin-core',
  match_kind: 'exact' as const, approximate_candidates: [],
  source: { title: 'Lexique FR–EN–ZH', version: '2025.11.23',
    attribution: 'Lexique test authors', license: 'MIT',
    source_url: 'https://example.com/lexique/core',
    license_url: 'https://example.com/lexique/license' },
  sha256: 'a'.repeat(64),
  entries: [{ ordinal: 1, key: 'école', pronunciations: ['e.kɔl'], grammar: ['n', 'fem'],
    senses: [{ translations: ['学校', '学派'], definitions: [], senses: [] }] },
    { ordinal: 2, key: 'école', pronunciations: [], grammar: [],
      senses: [{ translations: ['流派'], definitions: [], senses: [] }] }],
};

export const record = {
  id: 1, headword: 'école', notes: '', example_fr: '', example_zh: '', example_sense: null, more_examples: [], revision: 1, created_at: 1000, updated_at: 1000,
  reference: { dictionary_id: 'builtin-core', dictionary: dictionary.source.title, lookup_key: 'école', version: dictionary.source.version,
    attribution: dictionary.source.attribution, license: dictionary.source.license,
    source_url: dictionary.source.source_url, license_url: dictionary.source.license_url, sha256: dictionary.sha256 },
  digest: [{ pronunciations: ['e.kɔl'], grammar: ['n', 'fem'], translation: '学校' },
    { pronunciations: [], grammar: [], translation: '流派' }],
};

export const legacyRecord = { ...record, reference: { dictionary: 'FreeDict+WikDict français-中文', lookup_key: 'école', version: '2025.11.23',
  attribution: 'Karl Bartel; Wiktionary contributors', license: 'CC-BY-SA-3.0',
  source_url: 'https://download.freedict.org/dictionaries/fra-zho/2025.11.23/',
  license_url: 'https://creativecommons.org/licenses/by-sa/3.0/', sha256: dictionary.sha256 } };

interface Reply { readonly value?: unknown; readonly error?: unknown; readonly delay?: number; readonly gate?: string }
interface Call { readonly command: string; readonly args?: Record<string, unknown>; readonly options?: { readonly headers?: Readonly<Record<string, string>> } }
declare global {
  interface Window { testNative: { calls: Call[]; close: () => void; emit: (event: string, payload?: unknown) => void; release: (gate: string) => void } }
}

class NativeFixture {
  private readonly callbacks = new Map<number, (event: unknown) => void>();
  private readonly indexes: Record<string, number> = {};
  private readonly gates = new Map<string, () => void>();
  private readonly listeners = new Map<number, { event: string; handler: number }>();
  private readonly calls: Call[] = [];
  private captureRequest = 0;
  private cachedOcrImage: unknown = undefined;
  private readonly defaults: Record<string, unknown>;

  constructor(private readonly responses: Readonly<Record<string, readonly Reply[]>>, lookup: typeof dictionary) {
    this.defaults = { runtime_status: { version: '0.1.0', schemaVersion: 20, storage: 'sqlite', audioMigration: { pending: 0, failed: 0 } },
      'plugin:window|is_maximized': false,
      speech_pack_status: { installed: true, source: 'bundled', download_available: true },
      startup_status: { state: 'ready', operation: null, restored: null, retained_copies: [], error: null },
      startup_retry: { state: 'ready', operation: null, restored: null, retained_copies: [], error: null },
      sync_status: { state: 'disconnected', pending: 0, conflicts: 0, interval_minutes: 5, dataset_id: '1'.repeat(32), replica_id: '2'.repeat(32),
        folder_id: null, folder_name: null, account_email: null, last_sync_at: null, replica_rotated: false, cleanup_pending: false, client_mode: 'external', default_client_available: true, datasets: [], created_folder_id: null, report: null, error: null },
      dictionary_lookup: lookup, dictionary_recent_lookups: [], dictionary_settings: [{ id: 'builtin-core', title: 'Lexique FR–EN–ZH', content_hash: null, availability: 'available' }],
      vocabulary_find: null, vocabulary_list: [], vocabulary_sort: 'updated-desc', finish_close: null,
      grammar_list: [], grammar_get: null, grammar_sort: 'updated-desc', grammar_delete: null,
      learning_categories: [], category_delete: null, review_scope: { kind: 'all' },
      interface_preferences: { locale: 'zh', theme: 'neo_ink' },
      translation_settings: { preferences: { active_provider: 'disabled', source_language: 'auto', target_language: 'zh-CN', deepl: { tier: 'free' }, openai_compatible: { base_url: '', model: '' } }, keys: { deepl: 'missing', openai_compatible: 'missing' } },
      translation_cancel: null, translation_clear_key: null, translation_test_connection: null,
      ai_provider_settings: { profiles: [] }, ai_provider_clear_key: null, ai_provider_test_text: null,
      speech_preferences: { voice: 'female', wpm: 180 }, review_settings: { retention_percent: 90, new_limit: 20, review_limit: 50, new_cards_ignore_review_limit: false },
      review_queue: { queue: { cards: [], reason: null, available_at: null }, record: null, audio_pending: false, audio_error: null }, review_cards: [], speech_cached: null,
      review_undo_target: null, review_undo: { status: 'committed', queue_rebuilt: false }, review_auto_enroll: false, review_pause: false,
      review_batch_status: null, speech_retry_missing: 1, review_cancel_batch: null,
      selection_cancel: null, selection_shortcut: { shortcut: 'Ctrl+Alt+Shift+D', registered: true, error: null },
      ocr_locale: null, ocr_shortcut: { shortcut: 'Ctrl+Alt+Shift+O', registered: true, error: null },
      ocr_cancel: null, ocr_clear_cache: null, ocr_open_screen_recording_settings: null, ocr_onnx_cancel_download: null,
      ocr_tencent_credentials: { state: 'missing' },
      ocr_tencent_clear_credentials: { state: 'missing' },
      ocr_test_tencent_cloud: { host: 'ocr.tencentcloudapi.com', elapsed_ms: 88, detected_text: 'OK' },
      ocr_test_ai_vision: { host: 'localhost', model: 'qwen2.5-vl', text: 'OK', elapsed_ms: 120 },
      ocr_onnx_status: this.defaultOnnxStatus(),
      ocr_settings: {
        active_engine: 'web_worker', auto_fallback_to_local: false, merge_line_breaks: false,
        web_worker: { languages: 'fra+eng', upscale_small_images: true, auto_invert_dark: true, adaptive_threshold: false, psm_mode: 'auto', idle_timeout_minutes: 10 },
        apple_vision: { recognition_level: 'accurate', uses_language_correction: true, automatically_detects_language: true, recognition_languages: ['fr-FR', 'en-US', 'zh-Hans'] },
        onnx_local: { tier: 'mobile', language_pack: 'latin', threads: 0, idle_timeout_minutes: 10, execution_provider: 'cpu', active_runtime_version: null, active_pack_versions: {} },
        tencent_cloud: { action: 'general_basic', region: 'ap-guangzhou', language: 'auto', timeout_seconds: 15 },
        ai_vision: { profile_id: null, model_override: '', preset: 'plain_text', custom_prompt: '', max_image_side: 2048, jpeg_quality: 85, stream: true, timeout_seconds: 30 },
      },
      ocr_available_engines: [
        { engine_id: 'web_worker', supported: true, status: 'ready', reason: null },
        { engine_id: 'apple_vision', supported: false, status: 'need_config', reason: 'Apple Vision is only available on macOS' },
        { engine_id: 'onnx_local', supported: true, status: 'need_download', reason: 'Local ONNX model pack is not installed' },
        { engine_id: 'tencent_cloud', supported: true, status: 'need_config', reason: 'Tencent Cloud OCR is not configured' },
        { engine_id: 'ai_vision', supported: true, status: 'need_config', reason: 'AI Vision OCR is not configured' },
      ],
      review_progress: { revision: 0, card: { phase: 'new', memory: null, last_review_at: null, due_at: null } } };
  }
  private defaultOnnxStatus() {
    const empty = { installed_version: null, available_version: null, update_available: false, size: null, download_available: false };
    return {
      platform: 'windows-x64', manifest_version: null, manifest_cached: false,
      runtime: { id: 'onnxruntime-windows-x64', kind: 'runtime', tier: null, language: null, ...empty },
      packs: [
        { id: 'rapidocr-latin-mobile', kind: 'pack', tier: 'mobile', language: 'latin', ...empty },
        { id: 'rapidocr-ch-mobile', kind: 'pack', tier: 'mobile', language: 'ch', ...empty },
        { id: 'paddleocr-latin-server', kind: 'pack', tier: 'server', language: 'latin', ...empty },
        { id: 'paddleocr-ch-server', kind: 'pack', tier: 'server', language: 'ch', ...empty },
      ],
    };
  }
  private emit(event: string, payload: unknown = null) {
    if (event === 'selection-input' && payload && typeof payload === 'object' && (payload as { kind?: string }).kind === 'image') {
      this.cachedOcrImage = (payload as { image?: unknown }).image;
    }
    for (const [id, listener] of this.listeners) if (listener.event === event) this.callbacks.get(listener.handler)?.({ event, id, payload });
  }
  private availability() {
    const progress = (this.responses.review_progress?.[0]?.value ?? this.defaults.review_progress) as { card: { due_at: number | null } };
    const due = progress.card.due_at;
    const future = due !== null && due * 1000 > Date.now();
    return { progress, reason: this.defaults.review_pause ? 'paused' : future ? 'due' : null, available_at: future ? due : null };
  }
  private batch(args?: Record<string, unknown>) {
    const request = args?.request as { operation: string; vocabulary_ids: number[] };
    return this.defaults.review_batch_status = { operation: request.operation, cancelled: false,
      items: request.vocabulary_ids.map((vocabulary_id) => ({ vocabulary_id, created_cards: 2, error: null, audio_state: 'queued', audio_error: null })) };
  }
  private updateAiProviders(command: string, args?: Record<string, unknown>) {
    if (command !== 'ai_provider_settings' || !args?.config) return;
    const cfg = args.config as { profiles: readonly Record<string, unknown>[] };
    const rep = args.replacement as { profile_id: string } | null | undefined;
    const prev = (this.defaults.ai_provider_settings as { profiles: readonly { id: string; api_key_state: string }[] }).profiles;
    this.defaults.ai_provider_settings = {
      profiles: cfg.profiles.map((p) => {
        const id = String(p.id);
        const oldState = prev.find((item) => item.id === id)?.api_key_state ?? 'missing';
        return { ...p, api_key_state: rep?.profile_id === id ? 'configured' : oldState };
      }),
    };
  }
  private settings(command: string, args?: Record<string, unknown>) {
    this.updateAiProviders(command, args);
    if (command === 'translation_settings' && args?.preferences) {
      const current = this.defaults.translation_settings as { preferences: unknown; keys: unknown };
      this.defaults.translation_settings = { ...current, preferences: args.preferences };
    }
    const settingKey = { speech_preferences: 'preferences', interface_preferences: 'preferences', review_settings: 'settings', review_scope: 'scope', ocr_settings: 'update' }[command];
    if (settingKey && args?.[settingKey]) this.defaults[command] = args[settingKey];
    const booleanKey = { review_auto_enroll: 'enabled', review_pause: 'paused' }[command];
    if (booleanKey && typeof args?.[booleanKey] === 'boolean') this.defaults[command] = args[booleanKey];
  }
  private capture(args?: Record<string, unknown>) {
    const request = ++this.captureRequest;
    this.emit('selection-input', { kind: 'pending', request });
    this.emit('selection-input', { kind: 'captured', request, text: args?.text ?? '' });
    return null;
  }
  private lookupReply(command: string, args?: Record<string, unknown>) {
    if (command === 'cefr_settings') return { row_count: null };
    if (command === 'cefr_lookup') return { imported: false, entries: (args?.queries as { key: string; sense: { sense_id: string } | null }[])
      .map((query) => ({ key: query.key, sense_id: query.sense?.sense_id ?? null, level: null })) };
    if (command === 'conjugation_lookup') return { query: args?.key, match_kind: 'exact', tables: [] };
    if (command === 'frequency_lookup') return { source: { title: 'Lexique 3.83', version: '3.83', attribution: 'Boris New; Christophe Pallier',
      license: 'CC BY-SA 4.0', source_url: 'https://www.lexique.org/databases/Lexique383/Lexique383.tsv', license_url: 'https://creativecommons.org/licenses/by-sa/4.0/' },
      metric: 'freqlemfilms2', entries: (args?.keys as string[]).map((key) => ({ key, lemma: null, per_million: null, reason: 'not_found', parts: [], candidates: [] })) };
  }
  private ocrRecognize(args?: Record<string, unknown>) {
    const request = (args?.request ?? {}) as { request_id?: number; engine_id?: string | null };
    const prefs = this.defaults.ocr_settings as { active_engine: string };
    const engineId = request.engine_id ?? prefs.active_engine;
    if (!this.cachedOcrImage) throw { code: 'invalid_response', message: 'No cached screenshot available for recognition' };
    if (engineId === 'web_worker') return { kind: 'web_worker_payload', request_id: request.request_id ?? 1, image: this.cachedOcrImage };
    if (engineId === 'onnx_local') throw { code: 'model_missing', message: 'Local ONNX OCR engine is not installed' };
    throw { code: 'unconfigured', message: `${engineId} is not configured` };
  }
  private updateTencentOcr(command: string, args?: Record<string, unknown>) {
    if (command !== 'ocr_tencent_credentials' && command !== 'ocr_tencent_clear_credentials') return;
    const configured = command === 'ocr_tencent_credentials' && Boolean(args?.update);
    const cleared = command === 'ocr_tencent_clear_credentials';
    if (!configured && !cleared) return;
    this.defaults.ocr_tencent_credentials = { state: configured ? 'configured' : 'missing' };
    const engines = this.defaults.ocr_available_engines as readonly { engine_id: string; supported: boolean; status: string; reason: string | null }[];
    this.defaults.ocr_available_engines = engines.map((engine) => engine.engine_id === 'tencent_cloud'
      ? { ...engine, status: configured ? 'ready' : 'need_config', reason: configured ? null : 'Tencent Cloud OCR credentials are not configured' }
      : engine);
  }
  private ocrReply(command: string, args?: Record<string, unknown>) {
    if (command === 'ai_provider_delete_profile') {
      const id = String(args?.profileId ?? '');
      const prev = (this.defaults.ai_provider_settings as { profiles: readonly { id: string }[] }).profiles;
      const next = { profiles: prev.filter((item) => item.id !== id) };
      this.defaults.ai_provider_settings = next;
      return { handled: true, value: next };
    }
    if (command === 'ocr_clear_cache') { this.cachedOcrImage = undefined; return { handled: true, value: null }; }
    if (command === 'ocr_recognize') return { handled: true, value: this.ocrRecognize(args) };
    if (command === 'ocr_tencent_credentials' || command === 'ocr_tencent_clear_credentials') {
      this.updateTencentOcr(command, args);
      return { handled: true, value: this.defaults.ocr_tencent_credentials };
    }
    if (command === 'dictionary_recent_lookups') return { handled: true, value: this.recentLookups(args) };
    return { handled: false, value: undefined };
  }
  private defaultReply(command: string, args?: Record<string, unknown>) {
    const special = this.ocrReply(command, args);
    if (special.handled) return special.value;
    const lookup = this.lookupReply(command, args);
    if (lookup) return lookup;
    if (command === 'selection_capture') return this.capture(args);
    if (command === 'review_add_batch') return this.batch(args);
    this.settings(command, args);
    if (command === 'review_availability') return this.availability();
    const value=['vocabulary_sort', 'grammar_sort'].includes(command) ? args?.sort ?? this.defaults[command] : this.defaults[command];
    return command === 'review_queue' ? this.queueResponse(value) : value;
  }
  private recentLookups(args?: Record<string, unknown>) {
    if (typeof args?.headword === 'string') {
      const headword = args.headword.normalize('NFC'), recent = this.defaults.dictionary_recent_lookups as string[];
      this.defaults.dictionary_recent_lookups = [headword, ...recent.filter((value) => value !== headword)].slice(0, 10);
    }
    return this.defaults.dictionary_recent_lookups;
  }
  private eventFailure(command: string, args?: Record<string, unknown>) {
    const key = `${command}:${String(args?.event)}`, replies = this.responses[key];
    if (!replies) return;
    const index = this.indexes[key] ?? 0; this.indexes[key] = index + 1;
    const error = replies[Math.min(index, replies.length - 1)].error;
    if (error !== undefined) throw error;
  }
  private pluginReply(command: string, args?: Record<string, unknown>) {
    if (command === 'plugin:window|is_maximized') return this.defaults[command];
    if (command === 'plugin:window|toggle_maximize') { this.defaults['plugin:window|is_maximized'] = !this.defaults['plugin:window|is_maximized']; return null; }
    if (!command.startsWith('plugin:event|')) return null;
    this.eventFailure(command, args);
    if (command === 'plugin:event|listen') {
      const id = Math.max(0, ...this.listeners.keys()) + 1;
      this.listeners.set(id, { event: String(args?.event), handler: Number(args?.handler) }); return id;
    }
    this.listeners.delete(Number(args?.eventId)); return null;
  }
  private async invoke(command: string, args?: Record<string, unknown>, options?: Call['options']) {
    this.calls.push(options === undefined ? { command, args } : { command, args, options });
    const key = command === 'sync_action' ? `${command}:${(args?.action as { action: string }).action}` : command;
    const queue = this.responses[key];
    if (!queue) return command.startsWith('plugin:') ? this.pluginReply(command, args) : this.defaultReply(command, args);
    const index = this.indexes[key] ?? 0; this.indexes[key] = index + 1;
    const response = queue[Math.min(index, queue.length - 1)];
    if (response.gate) await new Promise<void>((resolve) => { this.gates.set(response.gate!, resolve); });
    else if (response.delay) await new Promise((resolve) => setTimeout(resolve, response.delay));
    if (response.error !== undefined) throw response.error;
    return this.response(command, response.value, args);
  }
  private response(command: string, value: unknown, args?: Record<string, unknown>) {
    if (command === 'review_scope') this.defaults[command] = value;
    if (command === 'ocr_image') { this.emit('selection-input', value); return null; }
    if (command === 'vocabulary_save') this.defaults.vocabulary_find = (value as { record: unknown }).record;
    if (command === 'grammar_save' || command === 'grammar_card_save') this.defaults.grammar_get = (value as { record: unknown }).record;
    if (command === 'review_add_batch') return this.batchResponse(value, args);
    return command === 'review_queue' ? this.queueResponse(value) : value;
  }
  private queueResponse(value: unknown) {
    const view=value as { queue: { cards: { id:number; vocabulary_id:number; kind:string }[] }; record:typeof record|null; audio_pending:boolean; window?:unknown };
    if (!view || view.window !== undefined) return value;
    const audio=this.responses.speech_cached?.[0]?.value ?? { bytes: [79,103,103,83], voice: 'female' };
    return { ...view, summary: { scope: this.defaults.review_scope, admitted_count:view.queue.cards.length,audio_pending_count:view.audio_pending?1:0,missing_vocabulary_ids:[],verification_pending:false,learning_day:'2026-11-04',timezone:'UTC',revision:0,unknown_legacy:false },
      window:view.queue.cards.map((card)=>({ card,record:{...view.record,id:card.vocabulary_id},progress:this.responses.review_progress?.[0]?.value ?? this.defaults.review_progress,
        version:card.kind==='listening'?'a'.repeat(64):null,content_hash:card.kind==='listening'?'b'.repeat(64):null,audio:card.kind==='listening'?audio:null })),
      delta: { before_revision:null,after_revision:0,removed:[],order:view.queue.cards.map((card)=>card.id) },
      metrics:{metadata_candidates:view.queue.cards.length,strict_probes:0,compressed_bytes:0,payload_bytes:0,validation_wait_ms:0,metadata_loaded_rows:0,parsed_progress:0,metadata_rebuilt:false,rebuild_reason:null,database_ms:0} };
  }
  private batchResponse(value: unknown, args?: Record<string, unknown>) {
    const batch = value as { operation: string };
    const request = args?.request as { operation: string };
    return this.defaults.review_batch_status = batch.operation === 'fixture' ? { ...batch, operation: request.operation } : batch;
  }
  keepStartupBridge() {
    const native = Reflect.get(window, '__TAURI_INTERNALS__') as { invoke: (command: string, args?: Record<string, unknown>, options?: Call['options']) => Promise<unknown> };
    const learningInvoke = native.invoke;
    native.invoke = (command, args, options) => command.startsWith('plugin:event|') || ['startup_status', 'startup_retry'].includes(command)
      ? this.invoke(command, args, options) : learningInvoke(command, args, options);
  }
  install() {
    window.testNative = { calls: this.calls, close: () => this.emit('lexique-close-requested'), emit: (event, payload) => this.emit(event, payload),
      release: (gate) => { this.gates.get(gate)?.(); this.gates.delete(gate); } };
    Object.defineProperty(window, '__TAURI_EVENT_PLUGIN_INTERNALS__', { value: {
      unregisterListener: (_event: string, id: number) => { this.listeners.delete(id); },
    } });
    Object.defineProperty(window, 'isTauri', { value: true });
    Object.defineProperty(window, '__TAURI_INTERNALS__', { value: {
      metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
      transformCallback: (callback: (event: unknown) => void) => { const id = Math.max(0, ...this.callbacks.keys()) + 1; this.callbacks.set(id, callback); return id; },
      unregisterCallback: (id: number) => this.callbacks.delete(id),
      invoke: (command: string, args?: Record<string, unknown>, options?: Call['options']) => this.invoke(command, args, options),
    } });
  }
}

export async function nativeFixture(page: Page, responses: Readonly<Record<string, readonly Reply[]>> = {}) {
  // Serialize the complete self-contained fixture, so browser callbacks share one registry.
  await page.addInitScript(`new (${NativeFixture.toString()})(${JSON.stringify(responses)}, ${JSON.stringify(dictionary)}).install();`);
}

export async function nativeFixtureSetup<Arg>(page: Page, initialize: (data: Arg) => void, data: Arg) {
  await page.addInitScript(`const startupFixture = new (${NativeFixture.toString()})({}, ${JSON.stringify(dictionary)});
    startupFixture.install(); (${initialize.toString()})(${JSON.stringify(data)}); startupFixture.keepStartupBridge();`);
}

export async function collect(page: Page) {
  await page.goto('/');
  await page.getByLabel('法语词或词组').fill('école');
  await page.getByRole('button', { name: '查词', exact: true }).click();
  await page.getByRole('button', { name: '加入生词本', exact: true }).click();
}
