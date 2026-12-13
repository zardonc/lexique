import { useState } from 'react';
import type { Locale } from './content';
import type { RuntimeAdapter } from './platform/runtime';
import type { TranslationPreferences } from './platform/translation';
import { Button } from './components/ui/button';
import { translationError } from './translation-errors';
import { googleTranslation, microsoftTranslation } from './translation-providers';

const labels = {
  zh: { category: '免凭据翻译服务', notice: '无需登录或密钥。通过固定官方主机上的非官方公开网页接口提供翻译，尽力而为；可用性可能受网络限制、频率限制或服务变更影响。', test: '测试连接', success: '连接成功', failure: '连接失败' },
  en: { category: 'Keyless translation service', notice: 'No sign-in or key required. Uses an unofficial public web endpoint on a fixed official host on a best-effort basis; network restrictions, rate limits or service changes may affect availability.', test: 'Test connection', success: 'Connection successful', failure: 'Connection failed' },
  fr: { category: 'Service de traduction sans identifiants', notice: 'Sans connexion ni clé. Utilise un point d’accès web public non officiel sur un hôte officiel fixe, sans garantie de disponibilité ; les restrictions réseau, les limites de fréquence ou les changements du service peuvent l’affecter.', test: 'Tester la connexion', success: 'Connexion réussie', failure: 'Échec de connexion' },
} as const;

export function KeylessTranslationSettings({ runtime, locale, preferences, provider }: { readonly runtime: RuntimeAdapter; readonly locale: Locale; readonly preferences: TranslationPreferences; readonly provider: 'google' | 'microsoft' }) {
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState('');
  const text = labels[locale];
  const service = provider === 'google' ? googleTranslation : microsoftTranslation;
  async function test() {
    setBusy(true); setMessage('');
    try {
      const result = await runtime.testTranslationConnection({ ...preferences, active_provider: provider });
      setMessage(`${text.success}: ${result.host} · ${result.elapsed_ms} ms`);
    } catch (error: unknown) { setMessage(`${text.failure}: ${translationError(locale, error)}`); }
    finally { setBusy(false); }
  }
  return <fieldset><legend>{service.names[locale]}</legend>
    <p>{text.category}</p><p>{service.host}</p><p>{text.notice}</p>
    <Button disabled={busy} onClick={() => void test()}>{text.test}</Button>
    {message && <p role="status">{message}</p>}
  </fieldset>;
}
