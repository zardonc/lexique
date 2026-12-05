import type { Locale } from './content';
import type { useOcrInput } from './use-ocr-input';
import { ScanText, X } from 'lucide-react';
import { Button } from './components/ui/button';

export const ocrMessages = {
  zh: { preview: '截图预览', recognize: '识别文字', cancel: '取消图片', screen: '截图查询',
    working: '正在本地识别…', failed: '图片或 OCR 处理失败：', empty: '没有识别到文字。请重新框选清晰的文字区域。',
    uncertain: '识别结果不确定，请对照截图核对并编辑原文。', confidence: '识别置信度：' },
  en: { preview: 'Screenshot preview', recognize: 'Recognize text', cancel: 'Cancel image', screen: 'Screen lookup',
    working: 'Recognizing locally…', failed: 'Image or OCR failed: ', empty: 'No text recognized. Select a clearer text region.',
    uncertain: 'Recognition is uncertain. Compare the screenshot and edit the text.', confidence: 'Recognition confidence: ' },
  fr: { preview: 'Aperçu de la capture', recognize: 'Reconnaître le texte', cancel: 'Annuler l’image', screen: 'Rechercher par capture',
    working: 'Reconnaissance locale…', failed: 'Échec de l’image ou de la reconnaissance : ', empty: 'Aucun texte reconnu. Sélectionnez une zone de texte plus nette.',
    uncertain: 'La reconnaissance est incertaine. Comparez la capture et corrigez le texte.', confidence: 'Confiance de reconnaissance : ' },
} as const;

export function OcrCapture({ ocr, locale, onCancel, onStart }: {
  readonly ocr: ReturnType<typeof useOcrInput>; readonly locale: Locale; readonly onCancel: () => void; readonly onStart: () => void;
}) {
  const text = ocrMessages[locale];
  return <><Button variant="outline" aria-label={text.screen} title={text.screen} onClick={() => { onStart(); ocr.screen(); }}><ScanText size={18} aria-hidden="true" /><span className="translation-capture-label">{text.screen}</span></Button>
    {ocr.image && <Button variant="outline" disabled={ocr.busy} onClick={() => { onStart(); ocr.recognize(); }}>{text.recognize}</Button>}
    {(ocr.image || ocr.busy) && <Button variant="ghost" size="icon" aria-label={text.cancel} title={text.cancel} onClick={() => { ocr.cancel(); onCancel(); }}><X size={18} aria-hidden="true" /></Button>}
  </>;
}

export function OcrInput({ ocr, locale }: { readonly ocr: ReturnType<typeof useOcrInput>; readonly locale: Locale }) {
  const text = ocrMessages[locale];
  return <div className="ocr-input">
    {ocr.image && <img className="ocr-preview" src={ocr.image.data_url} alt={text.preview} />}
    {ocr.busy && <p role="status">{text.working} {Math.round(ocr.progress * 100)}%</p>}
    {ocr.error && <p role="alert">{text.failed}{ocr.error}</p>}
    {ocr.empty && <p role="alert">{text.empty}</p>}
    {ocr.confidence !== undefined && <p role="status">{text.confidence}{Math.round(ocr.confidence)}%</p>}
    {ocr.confidence !== undefined && ocr.confidence < 60 && <p role="alert">{text.uncertain}</p>}
  </div>;
}
