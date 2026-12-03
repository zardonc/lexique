import type { Locale } from './content';
import type { useOcrInput } from './use-ocr-input';
import { ScanText } from 'lucide-react';
import { Button } from './components/ui/button';

export const ocrMessages = {
  zh: { preview: '截图预览', recognize: '识别文字', cancel: '取消图片', screen: '截图查词',
    hint: '框选屏幕文字，在本地识别法语；结果最多保留前 5,000 字，可在原文中核对和修改。',
    working: '正在本地识别…', failed: '图片或 OCR 处理失败：', empty: '没有识别到文字。请重新框选清晰的文字区域。',
    uncertain: '识别结果不确定，请对照截图核对并编辑原文。', confidence: '识别置信度：' },
  en: { preview: 'Screenshot preview', recognize: 'Recognize text', cancel: 'Cancel image', screen: 'Screen lookup',
    hint: 'Select text on screen for local French OCR. Keep the first 5,000 characters, then check and edit the source text.',
    working: 'Recognizing locally…', failed: 'Image or OCR failed: ', empty: 'No text recognized. Select a clearer text region.',
    uncertain: 'Recognition is uncertain. Compare the screenshot and edit the text.', confidence: 'Recognition confidence: ' },
  fr: { preview: 'Aperçu de la capture', recognize: 'Reconnaître le texte', cancel: 'Annuler l’image', screen: 'Rechercher par capture',
    hint: 'Sélectionnez du texte à l’écran pour la reconnaissance locale du français. Les 5 000 premiers caractères sont conservés ; vérifiez et corrigez le texte source.',
    working: 'Reconnaissance locale…', failed: 'Échec de l’image ou de la reconnaissance : ', empty: 'Aucun texte reconnu. Sélectionnez une zone de texte plus nette.',
    uncertain: 'La reconnaissance est incertaine. Comparez la capture et corrigez le texte.', confidence: 'Confiance de reconnaissance : ' },
} as const;

export function OcrInput({ ocr, locale, onCancel, onStart }: {
  readonly ocr: ReturnType<typeof useOcrInput>; readonly locale: Locale; readonly onCancel: () => void; readonly onStart: () => void;
}) {
  const text = ocrMessages[locale];
  return <div className="ocr-input">
    <Button variant="outline" onClick={() => { onStart(); ocr.screen(); }}><ScanText size={18} aria-hidden="true" />{text.screen}</Button>
    <p className="dictionary-hint">{text.hint}</p>
    {ocr.image && <><img className="ocr-preview" src={ocr.image.data_url} alt={text.preview} />
      <button type="button" disabled={ocr.busy} onClick={() => { onStart(); ocr.recognize(); }}>{text.recognize}</button></>}
    {(ocr.image || ocr.busy) && <button type="button" onClick={() => { ocr.cancel(); onCancel(); }}>{text.cancel}</button>}
    {ocr.busy && <p role="status">{text.working} {Math.round(ocr.progress * 100)}%</p>}
    {ocr.error && <p role="alert">{text.failed}{ocr.error}</p>}
    {ocr.empty && <p role="alert">{text.empty}</p>}
    {ocr.confidence !== undefined && <p role="status">{text.confidence}{Math.round(ocr.confidence)}%</p>}
    {ocr.confidence !== undefined && ocr.confidence < 60 && <p role="alert">{text.uncertain}</p>}
  </div>;
}
