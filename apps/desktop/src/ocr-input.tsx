import { ScanText, X } from 'lucide-react';
import { Button } from './components/ui/button';
import type { Locale } from './content';
import {
  aiVisionPresetLabels, aiVisionQuickPresets, ocrEngineNames, ocrEngineStatuses, ocrErrorLabels,
} from './ocr-content';
import type {
  OcrEngineId, OcrErrorCode, OnnxLanguagePack, OnnxModelTier,
} from './platform/ocr';
import type { useOcrInput } from './use-ocr-input';

export const ocrMessages = {
  zh: {
    preview: '截图预览', recognize: '识别文字', cancel: '取消图片', screen: '截图查询',
    engine: 'OCR 引擎', aiPresetsGroup: 'AI 视觉识别预设',
    working: '正在识别…', failed: '图片或 OCR 处理失败：',
    empty: '没有识别到文字。请重新框选清晰的文字区域。',
    uncertain: '识别结果不确定，请对照截图核对并编辑原文。', confidence: '识别置信度：',
    retry: '重试', openSettings: '前往 OCR 设置', useLocal: '使用本地引擎重识别',
    openScreenRecording: '打开系统屏幕录制设置',
    fallbackPrefix: '已回退至', fallbackCause: '失败',
    unreadyPrefix: '当前所选 OCR 引擎暂未就绪：',
  },
  en: {
    preview: 'Screenshot preview', recognize: 'Recognize text', cancel: 'Cancel image', screen: 'Screen lookup',
    engine: 'OCR engine', aiPresetsGroup: 'AI Vision presets',
    working: 'Recognizing…', failed: 'Image or OCR failed: ',
    empty: 'No text recognized. Select a clearer text region.',
    uncertain: 'Recognition is uncertain. Compare the screenshot and edit the text.', confidence: 'Recognition confidence: ',
    retry: 'Retry', openSettings: 'Open OCR settings', useLocal: 'Re-run with local engine',
    openScreenRecording: 'Open Screen Recording settings',
    fallbackPrefix: 'Fell back to', fallbackCause: 'failed',
    unreadyPrefix: 'Selected OCR engine is not ready: ',
  },
  fr: {
    preview: 'Aperçu de la capture', recognize: 'Reconnaître le texte', cancel: 'Annuler l’image', screen: 'Rechercher par capture',
    engine: 'Moteur OCR', aiPresetsGroup: 'Préréglages vision IA',
    working: 'Reconnaissance…', failed: 'Échec de l’image ou de la reconnaissance : ',
    empty: 'Aucun texte reconnu. Sélectionnez une zone de texte plus nette.',
    uncertain: 'La reconnaissance est incertaine. Comparez la capture et corrigez le texte.', confidence: 'Confiance de reconnaissance : ',
    retry: 'Réessayer', openSettings: 'Ouvrir les réglages OCR', useLocal: 'Relancer en local',
    openScreenRecording: 'Ouvrir les réglages d’enregistrement d’écran',
    fallbackPrefix: 'Repli vers', fallbackCause: 'en échec',
    unreadyPrefix: 'Le moteur OCR sélectionné n’est pas prêt : ',
  },
} as const;

const onnxResultTierLabels: Readonly<Record<Locale, Readonly<Record<OnnxModelTier, string>>>> = {
  zh: { mobile: '轻量', server: '高精度' },
  en: { mobile: 'Mobile', server: 'Server' },
  fr: { mobile: 'Léger', server: 'Serveur' },
};
const onnxResultLanguageLabels: Readonly<Record<Locale, Readonly<Record<OnnxLanguagePack, string>>>> = {
  zh: { latin: '法语 / 拉丁', ch: '中英' },
  en: { latin: 'Latin / FR', ch: 'CN / EN' },
  fr: { latin: 'Latin / FR', ch: 'CN / EN' },
};

const settingsErrorCodes = new Set<OcrErrorCode>([
  'permission_denied', 'model_missing', 'checksum_mismatch', 'unconfigured', 'auth_failed',
]);

function AiOcrPresets({ ocr, locale, onStart }: {
  readonly ocr: ReturnType<typeof useOcrInput>; readonly locale: Locale; readonly onStart: () => void;
}) {
  if (ocr.selectedEngine !== 'ai_vision' || !ocr.availableEngines?.some((engine) => engine.engine_id === 'ai_vision' && engine.status === 'ready')) return null;
  const preset = ocr.overridePreset ?? ocr.preferences?.ai_vision.preset ?? 'plain_text';
  const text = ocrMessages[locale], presets = aiVisionPresetLabels[locale];
  return <select className="ocr-engine-select" aria-label={text.aiPresetsGroup} title={text.aiPresetsGroup} value={preset}
    onChange={(event) => {
      const next = [...aiVisionQuickPresets, 'custom' as const].find((item) => item === event.target.value);
      if (next) { onStart(); ocr.switchEngine('ai_vision', { preset: next }); }
    }}>{aiVisionQuickPresets.map((value) => <option key={value} value={value}>{presets[value]}</option>)}
    {preset === 'custom' && <option value="custom">{presets.custom}</option>}
  </select>;
}

export function OcrCapture({ ocr, locale, onCancel, onStart }: {
  readonly ocr: ReturnType<typeof useOcrInput>; readonly locale: Locale; readonly onCancel: () => void; readonly onStart: () => void;
}) {
  const text = ocrMessages[locale], names = ocrEngineNames[locale], statuses = ocrEngineStatuses[locale];
  const supported = (ocr.availableEngines ?? []).filter((engine) => engine.supported);
  const options = supported.length ? supported : [{ engine_id: 'web_worker' as const, supported: true, status: 'ready' as const, reason: null }];
  const engineOptions = options.map((engine) => ({
    value: engine.engine_id, engine: engine.engine_id,
    label: engine.status === 'ready' ? names[engine.engine_id] : `${names[engine.engine_id]} (${statuses[engine.status]})`,
  }));
  return <>
    <Button variant="outline" size="icon" aria-label={text.screen} title={text.screen} onClick={() => { onStart(); ocr.screen(); }}>
      <ScanText size={20} aria-hidden="true" />
    </Button>
    <select className="ocr-engine-select" aria-label={text.engine} title={text.engine} value={ocr.selectedEngine}
      onChange={(event) => {
        const option = engineOptions.find((item) => item.value === event.target.value);
        if (option) { onStart(); ocr.switchEngine(option.engine); }
      }}>
      {engineOptions.map((option) => <option key={option.value} value={option.value}>{option.label}</option>)}
    </select>
    <AiOcrPresets ocr={ocr} locale={locale} onStart={onStart} />
    {ocr.image && <Button variant="outline" disabled={ocr.busy} onClick={() => { onStart(); ocr.recognize(); }}>{text.recognize}</Button>}
    {(ocr.image || ocr.busy) && <Button variant="ghost" size="icon" aria-label={text.cancel} title={text.cancel} onClick={() => { ocr.cancel(); onCancel(); }}><X size={18} aria-hidden="true" /></Button>}
  </>;
}

function resolveLocalFallbackEngine(ocr: ReturnType<typeof useOcrInput>): OcrEngineId {
  const apple = (ocr.availableEngines ?? []).find((engine) => engine.engine_id === 'apple_vision');
  return apple?.supported && apple.status === 'ready' ? 'apple_vision' : 'web_worker';
}

function describeErrorActions(ocr: ReturnType<typeof useOcrInput>, code: OcrErrorCode) {
  const isPermission = code === 'permission_denied';
  const localEngine = resolveLocalFallbackEngine(ocr);
  const hasRunError = Boolean(ocr.error);
  return {
    isPermission,
    localEngine,
    canRetry: Boolean(ocr.image) && hasRunError,
    needsSettings: settingsErrorCodes.has(code) || !hasRunError,
    canFallbackLocal: Boolean(ocr.image) && hasRunError && !isPermission && ocr.selectedEngine !== localEngine,
  };
}

function OcrErrorAlert({ ocr, locale, onStart, onOcrSettings }: {
  readonly ocr: ReturnType<typeof useOcrInput>; readonly locale: Locale; readonly onStart: () => void; readonly onOcrSettings: () => void;
}) {
  const activeError = ocr.error ?? ocr.capabilityError;
  if (!activeError) return null;
  const text = ocrMessages[locale], label = ocrErrorLabels[locale][activeError.code];
  const flags = describeErrorActions(ocr, activeError.code);
  const detail = activeError.message ? ` (${activeError.message})` : '';
  return <div className="ocr-error-alert" role="alert">
    <p>{text.failed}{label}{detail}</p>
    <div className="ocr-error-actions">
      {flags.isPermission && <Button variant="outline" onClick={ocr.openScreenRecordingSettings}>{text.openScreenRecording}</Button>}
      {flags.canRetry && <Button variant="outline" onClick={() => { onStart(); ocr.recognize(); }}>{text.retry}</Button>}
      {flags.needsSettings && <Button variant="outline" onClick={onOcrSettings}>{text.openSettings}</Button>}
      {flags.canFallbackLocal && <Button variant="outline" onClick={() => { onStart(); ocr.switchEngine(flags.localEngine); }}>{text.useLocal}</Button>}
    </div>
  </div>;
}

function OcrUnreadyHint({ ocr, locale, onOcrSettings }: {
  readonly ocr: ReturnType<typeof useOcrInput>; readonly locale: Locale; readonly onOcrSettings: () => void;
}) {
  if (ocr.busy || ocr.error || ocr.capabilityError) return null;
  const selected = (ocr.availableEngines ?? []).find((engine) => engine.engine_id === ocr.selectedEngine);
  if (!selected || selected.status === 'ready') return null;
  const text = ocrMessages[locale], names = ocrEngineNames[locale], statuses = ocrEngineStatuses[locale];
  const reason = selected.reason ? ` — ${selected.reason}` : '';
  return <div className="ocr-unready-hint" role="status">
    <p>{text.unreadyPrefix}{names[selected.engine_id]} ({statuses[selected.status]}){reason}</p>
    <div className="ocr-error-actions">
      {selected.status === 'permission_denied' && <Button variant="outline" onClick={ocr.openScreenRecordingSettings}>{text.openScreenRecording}</Button>}
      <Button variant="outline" onClick={onOcrSettings}>{text.openSettings}</Button>
    </div>
  </div>;
}

function activeEngineLabel(ocr: ReturnType<typeof useOcrInput>, locale: Locale): string {
  const names = ocrEngineNames[locale], base = names[ocr.lastEngine!];
  if (ocr.lastEngine === 'ai_vision' && ocr.lastPreset) return `${base} · ${aiVisionPresetLabels[locale][ocr.lastPreset]}`;
  if (ocr.lastEngine === 'onnx_local' && ocr.lastOnnxPack) {
    return `${base} · ${onnxResultTierLabels[locale][ocr.lastOnnxPack.tier]} · ${onnxResultLanguageLabels[locale][ocr.lastOnnxPack.language]}`;
  }
  return base;
}

function OcrMetaBadge({ ocr, locale }: { readonly ocr: ReturnType<typeof useOcrInput>; readonly locale: Locale }) {
  if (ocr.busy || !ocr.lastEngine) return null;
  const text = ocrMessages[locale], names = ocrEngineNames[locale], activeEngineName = names[ocr.lastEngine];
  return <p className="ocr-meta" role="status">
    <span>{activeEngineLabel(ocr, locale)}</span>
    {ocr.elapsedMs !== undefined && <span> · {ocr.elapsedMs} ms</span>}
    {ocr.confidence !== undefined && <span> · {text.confidence}{Math.round(ocr.confidence)}%</span>}
    {ocr.fallbackFrom && <span className="ocr-fallback-badge"> · {text.fallbackPrefix} {activeEngineName} ({names[ocr.fallbackFrom.engine_id]} {text.fallbackCause})</span>}
  </p>;
}

export function OcrInput({ ocr, locale, onStart, onOcrSettings }: {
  readonly ocr: ReturnType<typeof useOcrInput>; readonly locale: Locale; readonly onStart: () => void; readonly onOcrSettings: () => void;
}) {
  const text = ocrMessages[locale];
  return <div className="ocr-input">
    {ocr.image && <img className="ocr-preview" src={ocr.image.data_url} alt={text.preview} />}
    {ocr.busy && <p role="status">{text.working} {Math.round(ocr.progress * 100)}%</p>}
    <OcrErrorAlert ocr={ocr} locale={locale} onStart={onStart} onOcrSettings={onOcrSettings} />
    <OcrUnreadyHint ocr={ocr} locale={locale} onOcrSettings={onOcrSettings} />
    {ocr.empty && <p role="alert">{text.empty}</p>}
    <OcrMetaBadge ocr={ocr} locale={locale} />
    {ocr.confidence !== undefined && ocr.confidence < 60 && <p role="alert">{text.uncertain}</p>}
  </div>;
}
