import { ScanText, X } from 'lucide-react';
import { Button } from './components/ui/button';
import type { Locale } from './content';
import { aiVisionPresetLabels, aiVisionQuickPresets, ocrEngineNames, ocrEngineStatuses, ocrErrorLabels } from './ocr-content';
import type { AiVisionOcrPreset, OcrEngineId, OcrErrorCode } from './platform/ocr';
import type { useOcrInput } from './use-ocr-input';

export const ocrMessages = {
  zh: {
    preview: '截图预览', recognize: '识别文字', cancel: '取消图片', screen: '截图查询',
    engine: 'OCR 引擎', aiPresetsGroup: 'AI 视觉识别预设', working: '正在识别…', failed: '图片或 OCR 处理失败：',
    empty: '没有识别到文字。请重新框选清晰的文字区域。',
    uncertain: '识别结果不确定，请对照截图核对并编辑原文。', confidence: '识别置信度：',
    retry: '重试', openSettings: '前往 OCR 设置', useLocal: '使用本地引擎重识别',
    openScreenRecording: '打开系统屏幕录制设置',
    fallbackPrefix: '已回退至', fallbackCause: '失败',
  },
  en: {
    preview: 'Screenshot preview', recognize: 'Recognize text', cancel: 'Cancel image', screen: 'Screen lookup',
    engine: 'OCR engine', aiPresetsGroup: 'AI Vision presets', working: 'Recognizing…', failed: 'Image or OCR failed: ',
    empty: 'No text recognized. Select a clearer text region.',
    uncertain: 'Recognition is uncertain. Compare the screenshot and edit the text.', confidence: 'Recognition confidence: ',
    retry: 'Retry', openSettings: 'Open OCR settings', useLocal: 'Re-run with local engine',
    openScreenRecording: 'Open Screen Recording settings',
    fallbackPrefix: 'Fell back to', fallbackCause: 'failed',
  },
  fr: {
    preview: 'Aperçu de la capture', recognize: 'Reconnaître le texte', cancel: 'Annuler l’image', screen: 'Rechercher par capture',
    engine: 'Moteur OCR', aiPresetsGroup: 'Préréglages vision IA', working: 'Reconnaissance…', failed: 'Échec de l’image ou de la reconnaissance : ',
    empty: 'Aucun texte reconnu. Sélectionnez une zone de texte plus nette.',
    uncertain: 'La reconnaissance est incertaine. Comparez la capture et corrigez le texte.', confidence: 'Confiance de reconnaissance : ',
    retry: 'Réessayer', openSettings: 'Ouvrir les réglages OCR', useLocal: 'Relancer en local',
    openScreenRecording: 'Ouvrir les réglages d’enregistrement d’écran',
    fallbackPrefix: 'Repli vers', fallbackCause: 'en échec',
  },
} as const;

const settingsErrorCodes = new Set<OcrErrorCode>([
  'permission_denied', 'model_missing', 'checksum_mismatch', 'unconfigured', 'auth_failed',
]);

export function OcrCapture({ ocr, locale, onCancel, onStart }: {
  readonly ocr: ReturnType<typeof useOcrInput>; readonly locale: Locale; readonly onCancel: () => void; readonly onStart: () => void;
}) {
  const text = ocrMessages[locale], names = ocrEngineNames[locale], statuses = ocrEngineStatuses[locale];
  const presets = aiVisionPresetLabels[locale];
  const supported = (ocr.availableEngines ?? []).filter((engine) => engine.supported);
  const options = supported.length ? supported : [{ engine_id: 'web_worker' as const, supported: true, status: 'ready' as const, reason: null }];
  const hasAiVision = options.some((engine) => engine.engine_id === 'ai_vision');
  const selectValue = ocr.selectedEngine === 'ai_vision' && ocr.overridePreset
    ? `ai_vision:${ocr.overridePreset}` : ocr.selectedEngine;
  function handleSelect(raw: string) {
    onStart();
    if (raw.startsWith('ai_vision:')) ocr.switchEngine('ai_vision', raw.slice('ai_vision:'.length) as AiVisionOcrPreset);
    else ocr.switchEngine(raw as OcrEngineId);
  }
  return <>
    <Button variant="outline" aria-label={text.screen} title={text.screen} onClick={() => { onStart(); ocr.screen(); }}>
      <ScanText size={18} aria-hidden="true" /><span className="translation-capture-label">{text.screen}</span>
    </Button>
    <select className="ocr-engine-select" aria-label={text.engine} title={text.engine} value={selectValue}
      onChange={(event) => handleSelect(event.target.value)}>
      {options.map((engine) => <option key={engine.engine_id} value={engine.engine_id}>
        {engine.status === 'ready' ? names[engine.engine_id] : `${names[engine.engine_id]} (${statuses[engine.status]})`}
      </option>)}
      {hasAiVision && <optgroup label={text.aiPresetsGroup}>
        {aiVisionQuickPresets.map((preset) => <option key={preset} value={`ai_vision:${preset}`}>
          {`${names.ai_vision} · ${presets[preset]}`}
        </option>)}
      </optgroup>}
    </select>
    {ocr.image && <Button variant="outline" disabled={ocr.busy} onClick={() => { onStart(); ocr.recognize(); }}>{text.recognize}</Button>}
    {(ocr.image || ocr.busy) && <Button variant="ghost" size="icon" aria-label={text.cancel} title={text.cancel} onClick={() => { ocr.cancel(); onCancel(); }}><X size={18} aria-hidden="true" /></Button>}
  </>;
}

function resolveLocalFallbackEngine(ocr: ReturnType<typeof useOcrInput>): OcrEngineId {
  const apple = (ocr.availableEngines ?? []).find((engine) => engine.engine_id === 'apple_vision');
  return apple?.supported && apple.status === 'ready' ? 'apple_vision' : 'web_worker';
}

function OcrErrorAlert({ ocr, locale, onStart, onOcrSettings }: {
  readonly ocr: ReturnType<typeof useOcrInput>; readonly locale: Locale; readonly onStart: () => void; readonly onOcrSettings: () => void;
}) {
  if (!ocr.error) return null;
  const text = ocrMessages[locale], label = ocrErrorLabels[locale][ocr.error.code];
  const needsSettings = settingsErrorCodes.has(ocr.error.code);
  const isPermission = ocr.error.code === 'permission_denied';
  const localEngine = resolveLocalFallbackEngine(ocr);
  const canFallbackLocal = Boolean(ocr.image) && !isPermission && ocr.selectedEngine !== localEngine;
  return <div className="ocr-error-alert" role="alert">
    <p>{text.failed}{label}{ocr.error.message ? ` (${ocr.error.message})` : ''}</p>
    <div className="ocr-error-actions">
      {isPermission && <Button variant="outline" onClick={ocr.openScreenRecordingSettings}>{text.openScreenRecording}</Button>}
      {ocr.image && <Button variant="outline" onClick={() => { onStart(); ocr.recognize(); }}>{text.retry}</Button>}
      {needsSettings && <Button variant="outline" onClick={onOcrSettings}>{text.openSettings}</Button>}
      {canFallbackLocal && <Button variant="outline" onClick={() => { onStart(); ocr.switchEngine(localEngine); }}>{text.useLocal}</Button>}
    </div>
  </div>;
}

function OcrMetaBadge({ ocr, locale }: { readonly ocr: ReturnType<typeof useOcrInput>; readonly locale: Locale }) {
  if (ocr.busy || !ocr.lastEngine) return null;
  const text = ocrMessages[locale], names = ocrEngineNames[locale], activeEngineName = names[ocr.lastEngine];
  const presetLabel = ocr.lastEngine === 'ai_vision' && ocr.lastPreset ? aiVisionPresetLabels[locale][ocr.lastPreset] : undefined;
  return <p className="ocr-meta" role="status">
    <span>{presetLabel ? `${activeEngineName} · ${presetLabel}` : activeEngineName}</span>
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
    {ocr.empty && <p role="alert">{text.empty}</p>}
    <OcrMetaBadge ocr={ocr} locale={locale} />
    {ocr.confidence !== undefined && ocr.confidence < 60 && <p role="alert">{text.uncertain}</p>}
  </div>;
}
