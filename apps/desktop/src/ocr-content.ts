import type { Locale } from './content';
import type { OcrEngineId, OcrEngineStatus, OcrErrorCode, WebWorkerLanguage, WebWorkerPsmMode } from './platform/ocr';

export const ocrEngineNames: Readonly<Record<Locale, Readonly<Record<OcrEngineId, string>>>> = {
  zh: {
    web_worker: '本地 Web Worker（内置）',
    apple_vision: 'Apple Vision（macOS 原生）',
    onnx_local: '本地 ONNX（Rapid / Paddle）',
    tencent_cloud: '腾讯云 OCR',
    ai_vision: 'AI 视觉识别',
  },
  en: {
    web_worker: 'Local Web Worker (built-in)',
    apple_vision: 'Apple Vision (macOS native)',
    onnx_local: 'Local ONNX (Rapid / Paddle)',
    tencent_cloud: 'Tencent Cloud OCR',
    ai_vision: 'AI Vision OCR',
  },
  fr: {
    web_worker: 'Web Worker local (intégré)',
    apple_vision: 'Apple Vision (macOS natif)',
    onnx_local: 'ONNX local (Rapid / Paddle)',
    tencent_cloud: 'Tencent Cloud OCR',
    ai_vision: 'Reconnaissance visuelle IA',
  },
};

export const ocrEngineStatuses: Readonly<Record<Locale, Readonly<Record<OcrEngineStatus, string>>>> = {
  zh: { ready: '就绪', need_download: '需下载模型', need_config: '待配置', permission_denied: '缺少权限' },
  en: { ready: 'Ready', need_download: 'Download required', need_config: 'Setup required', permission_denied: 'Permission denied' },
  fr: { ready: 'Prêt', need_download: 'Téléchargement requis', need_config: 'Configuration requise', permission_denied: 'Autorisation refusée' },
};

export const ocrErrorLabels: Readonly<Record<Locale, Readonly<Record<OcrErrorCode, string>>>> = {
  zh: {
    permission_denied: '缺少屏幕录制或系统识别权限',
    model_missing: '所需本地 OCR 模型未安装',
    checksum_mismatch: '模型校验失败',
    unconfigured: '所选 OCR 引擎尚未配置',
    auth_failed: 'OCR 凭据认证失败',
    quota_or_rate_limited: '服务额度不足或触发限流',
    timeout: 'OCR 识别超时',
    network_error: '网络连接失败',
    empty_text: '未识别到文字',
    invalid_response: 'OCR 处理失败',
    cancelled: '已取消识别',
  },
  en: {
    permission_denied: 'Screen recording or OCR permission denied',
    model_missing: 'Required local OCR model is not installed',
    checksum_mismatch: 'Model checksum mismatch',
    unconfigured: 'Selected OCR engine is not configured',
    auth_failed: 'OCR authentication failed',
    quota_or_rate_limited: 'Quota exceeded or rate limited',
    timeout: 'OCR recognition timed out',
    network_error: 'Network connection failed',
    empty_text: 'No text recognized',
    invalid_response: 'OCR processing failed',
    cancelled: 'Recognition cancelled',
  },
  fr: {
    permission_denied: 'Autorisation de capture ou de reconnaissance refusée',
    model_missing: 'Le modèle OCR local requis n’est pas installé',
    checksum_mismatch: 'Somme de contrôle du modèle invalide',
    unconfigured: 'Le moteur OCR sélectionné n’est pas configuré',
    auth_failed: 'Échec d’authentification OCR',
    quota_or_rate_limited: 'Quota dépassé ou limite atteinte',
    timeout: 'Délai d’attente OCR dépassé',
    network_error: 'Échec de connexion réseau',
    empty_text: 'Aucun texte reconnu',
    invalid_response: 'Échec du traitement OCR',
    cancelled: 'Reconnaissance annulée',
  },
};

export const webWorkerLanguageLabels: Readonly<Record<Locale, Readonly<Record<WebWorkerLanguage, string>>>> = {
  zh: { 'fra+eng': '法语 + 英语（fra+eng）', fra: '仅法语（fra）', eng: '仅英语（eng）' },
  en: { 'fra+eng': 'French + English (fra+eng)', fra: 'French only (fra)', eng: 'English only (eng)' },
  fr: { 'fra+eng': 'Français + anglais (fra+eng)', fra: 'Français uniquement (fra)', eng: 'Anglais uniquement (eng)' },
};

export const webWorkerPsmLabels: Readonly<Record<Locale, Readonly<Record<WebWorkerPsmMode, string>>>> = {
  zh: { auto: '自动（文本块 6 / 窄单行 7）', block: '统一文本块（PSM 6）', single_line: '单行文字（PSM 7）' },
  en: { auto: 'Auto (Block 6 / Single line 7)', block: 'Uniform block (PSM 6)', single_line: 'Single line (PSM 7)' },
  fr: { auto: 'Automatique (Bloc 6 / Ligne 7)', block: 'Bloc uniforme (PSM 6)', single_line: 'Ligne unique (PSM 7)' },
};

export const ocrSettingsMessages = {
  zh: {
    title: 'OCR',
    preview: '浏览器预览：OCR 引擎配置与预处理参数仅在桌面应用中可用。',
    loading: '正在读取 OCR 设置…',
    enginesTitle: '当前平台可用引擎',
    defaultEngine: '默认 OCR 引擎',
    mergeLineBreaks: '合并孤立断行',
    mergeHint: '将同一段落内的单换行合并为空格，保留空行分段。',
    webWorkerTitle: '优化版 Web Worker（内置离线）',
    languages: '识别语种',
    upscale: '小图 2× 放大',
    autoInvert: '暗色自动反色',
    adaptiveThreshold: '自适应二值化',
    psm: '页面分割模式（PSM）',
    idleTimeout: '空闲释放时长（分钟）',
    save: '保存 OCR 设置',
    saved: 'OCR 设置已保存。',
    failure: '保存或读取 OCR 设置失败：',
  },
  en: {
    title: 'OCR',
    preview: 'Browser preview: OCR engine settings and preprocessing options are available in the desktop app only.',
    loading: 'Loading OCR settings…',
    enginesTitle: 'Available engines on this platform',
    defaultEngine: 'Default OCR engine',
    mergeLineBreaks: 'Merge isolated line breaks',
    mergeHint: 'Join single line breaks inside paragraphs while preserving blank-line breaks.',
    webWorkerTitle: 'Optimized Web Worker (built-in offline)',
    languages: 'Recognition languages',
    upscale: '2× upscale small images',
    autoInvert: 'Auto-invert dark screenshots',
    adaptiveThreshold: 'Adaptive threshold',
    psm: 'Page segmentation mode (PSM)',
    idleTimeout: 'Idle unload timeout (minutes)',
    save: 'Save OCR settings',
    saved: 'OCR settings saved.',
    failure: 'OCR settings failed: ',
  },
  fr: {
    title: 'OCR',
    preview: 'Aperçu web : les réglages du moteur OCR sont disponibles uniquement dans l’application de bureau.',
    loading: 'Chargement des réglages OCR…',
    enginesTitle: 'Moteurs disponibles sur cette plateforme',
    defaultEngine: 'Moteur OCR par défaut',
    mergeLineBreaks: 'Fusionner les sauts de ligne isolés',
    mergeHint: 'Rassemble les retours à la ligne simples d’un paragraphe tout en conservant les sauts de paragraphe.',
    webWorkerTitle: 'Web Worker optimisé (hors ligne intégré)',
    languages: 'Langues de reconnaissance',
    upscale: 'Agrandissement 2× des petites images',
    autoInvert: 'Inversion automatique des captures sombres',
    adaptiveThreshold: 'Seuillage adaptatif',
    psm: 'Mode de segmentation (PSM)',
    idleTimeout: 'Délai de déchargement inactif (minutes)',
    save: 'Enregistrer les réglages OCR',
    saved: 'Réglages OCR enregistrés.',
    failure: 'Échec des réglages OCR : ',
  },
} as const;
