import { Input } from './components/ui/input';
import { Button } from './components/ui/button';
import { useToast } from './components/ui/toast';
import { useCallback, useEffect, useState } from 'react';
import { AiProviderSettingsSection } from './ai-provider-settings';
import type { Locale } from './content';
import type { RuntimeAdapter } from './platform/runtime';
import type { AiProviderProfileView, TranslationPreferences, TranslationSettings } from './platform/translation';
import { translationError } from './translation-errors';
import { KeylessTranslationSettings } from './translation-keyless-settings';
import { googleTranslation, microsoftTranslation } from './translation-providers';
import { SettingsTabs } from './settings-tabs';

const labels = {
  zh: { title: 'AI 与服务', translationHeading: '在线翻译服务', provider: '当前翻译服务', disabled: '未启用', tier: 'DeepL 套餐', profile: '绑定 AI 配置', noProfile: '未选择（使用旧版配置）', modelOverride: '翻译模型覆写（可选）', url: '服务地址', model: '模型', key: '替换 API 密钥', state: '已保存的密钥状态', missing: '未配置', configured: '已配置', unreadable: '无法读取', clear: '清除密钥', save: '保存服务设置', test: '测试连接', success: '连接成功', saved: '服务设置已保存', preview: 'AI 与在线翻译设置仅在桌面应用中可用。', failure: '服务设置操作失败' },
  en: { title: 'AI & services', translationHeading: 'Online translation', provider: 'Translation service', disabled: 'Disabled', tier: 'DeepL plan', profile: 'Bound AI profile', noProfile: 'None (legacy config)', modelOverride: 'Translation model override (optional)', url: 'Service URL', model: 'Model', key: 'Replace API key', state: 'Saved key status', missing: 'Missing', configured: 'Configured', unreadable: 'Unreadable', clear: 'Clear key', save: 'Save service settings', test: 'Test connection', success: 'Connection successful', saved: 'Service settings saved', preview: 'AI and online translation settings are available in the desktop app.', failure: 'Service settings failed' },
  fr: { title: 'IA et services', translationHeading: 'Traduction en ligne', provider: 'Service de traduction', disabled: 'Désactivé', tier: 'Offre DeepL', profile: 'Profil IA lié', noProfile: 'Aucun (ancienne config)', modelOverride: 'Modèle de traduction (optionnel)', url: 'Adresse du service', model: 'Modèle', key: 'Remplacer la clé API', state: 'État de la clé enregistrée', missing: 'Absente', configured: 'Configurée', unreadable: 'Illisible', clear: 'Effacer la clé', save: 'Enregistrer le service', test: 'Tester la connexion', success: 'Connexion réussie', saved: 'Service enregistré', preview: 'Les paramètres IA et de traduction sont disponibles dans l’application de bureau.', failure: 'Échec du service' },
} as const;
const openaiNames = { zh: 'AI 模型翻译', en: 'AI model translation', fr: 'Traduction par modèle IA' } as const;
const damagedStore = { zh: '若凭据文件整体损坏，清除或替换密钥将保留加密备份，另一服务可能也需重新配置。', en: 'If the credential file is damaged, clearing or replacing a key preserves an encrypted backup; the other service may also need reconfiguration.', fr: 'Si le fichier des clés est endommagé, son remplacement conserve une sauvegarde chiffrée ; l’autre service peut aussi devoir être reconfiguré.' } as const;

const emptyKeys = { deepl: '', openai_compatible: '' } as const;
const serviceTabs = {
  zh: { keyless: '免密钥服务', openai: 'AI 翻译', profiles: 'AI 配置', manage: '管理 AI 配置' },
  en: { keyless: 'Keyless services', openai: 'AI translation', profiles: 'AI profiles', manage: 'Manage AI profiles' },
  fr: { keyless: 'Services sans clé', openai: 'Traduction IA', profiles: 'Profils IA', manage: 'Gérer les profils IA' },
} as const;

function sanitizeBinding(current: TranslationSettings | null | undefined, profiles: readonly AiProviderProfileView[]) {
  const boundId = current?.preferences.openai_compatible.profile_id;
  if (!current || !boundId || profiles.some((p) => p.id === boundId)) return current;
  return {
    ...current,
    preferences: { ...current.preferences, openai_compatible: { ...current.preferences.openai_compatible, profile_id: undefined } },
  };
}

type Slot = 'deepl' | 'openai_compatible';
type DraftKeys = { readonly deepl: string; readonly openai_compatible: string };

function useTranslationSettingsState(opts: {
  readonly runtime: RuntimeAdapter; readonly locale: Locale; readonly active: boolean; readonly text: (typeof labels)[Locale];
}) {
  const { runtime, locale, active, text } = opts;
  const notify = useToast();
  const [settings, setSettings] = useState<TranslationSettings | null>();
  const [aiProfiles, setAiProfiles] = useState<readonly AiProviderProfileView[]>([]);
  const [keys, setKeys] = useState<DraftKeys>(emptyKeys);
  const [message, setMessage] = useState(''), [busy, setBusy] = useState(false);
  const refreshSettings = useCallback((profiles: readonly AiProviderProfileView[]) => {
    void runtime.translationSettings(locale).then((value) => {
      setSettings((current) => sanitizeBinding(value ?? current, profiles));
    }).catch((error: unknown) => { setMessage(`${text.failure}: ${translationError(locale, error)}`); });
  }, [runtime, locale, text.failure]);
  const handleProfilesChange = useCallback((next: readonly AiProviderProfileView[], mutated?: boolean) => {
    setAiProfiles(next);
    setSettings((current) => sanitizeBinding(current, next));
    if (mutated) refreshSettings(next);
  }, [refreshSettings]);
  useEffect(() => { if (!active) setKeys(emptyKeys); }, [active]);
  useEffect(() => {
    let mounted = true;
    void runtime.translationSettings(locale).then((value) => { if (mounted) setSettings(value); })
      .catch((error: unknown) => { if (mounted) setMessage(`${text.failure}: ${translationError(locale, error)}`); });
    return () => { mounted = false; setKeys(emptyKeys); };
  }, [runtime, locale, text.failure]);
  async function runAction(task: () => Promise<void>) {
    setBusy(true); setMessage('');
    try { await task(); } catch (error: unknown) { setMessage(`${text.failure}: ${translationError(locale, error)}`); } finally { setBusy(false); }
  }
  const save = (slot?: Slot) => runAction(async () => {
    if (!settings) return;
    const replacement = slot && keys[slot] ? { provider: slot, key: keys[slot] } : undefined;
    const next = await runtime.translationSettings(locale, settings.preferences, replacement);
    if (!next) throw new Error(text.preview);
    setSettings(next); if (slot) setKeys({ ...keys, [slot]: '' }); notify(text.saved);
  });
  const clear = (slot: Slot) => runAction(async () => {
    if (!settings) return;
    await runtime.translationClearKey(slot);
    const next = await runtime.translationSettings(locale);
    if (next) setSettings({ ...next, preferences: settings.preferences }); setKeys({ ...keys, [slot]: '' });
  });
  const test = (slot: Slot) => runAction(async () => {
    if (!settings) return;
    const result = await runtime.testTranslationConnection({ ...settings.preferences, active_provider: slot }, keys[slot] ? { provider: slot, key: keys[slot] } : undefined);
    setMessage(`${text.success}: ${result.host} · ${result.elapsed_ms} ms`);
  });
  return { settings, setSettings, aiProfiles, keys, setKeys, message, busy, handleProfilesChange, save, clear, test };
}

function activeProviderButtonLabel(locale: Locale) {
  return locale === 'zh' ? '保存当前翻译服务' : locale === 'fr' ? 'Enregistrer le service actif' : 'Save active service';
}

function providerTab(provider: string) {
  if (provider === 'deepl') return 'deepl';
  if (provider === 'openai_compatible') return 'openai';
  return 'keyless';
}

function isTranslationProvider(value: string): value is TranslationPreferences['active_provider'] {
  return ['disabled', 'google', 'microsoft', 'deepl', 'openai_compatible'].includes(value);
}

function openaiKeyState(settings: TranslationSettings, profiles: readonly AiProviderProfileView[]) {
  const binding = settings.preferences.openai_compatible.profile_id;
  if (!binding) return settings.keys.openai_compatible;
  return profiles.find((profile) => profile.id === binding)?.api_key_state ?? 'missing';
}

export function TranslationSettingsPanel({ runtime, locale, active = true }: {
  readonly runtime: RuntimeAdapter; readonly locale: Locale; readonly active?: boolean;
}) {
  const text = labels[locale];
  const tabLabels = serviceTabs[locale];
  const [selectedTab, setTab] = useState<string>();
  const { settings, setSettings, aiProfiles, keys, setKeys, message, busy, handleProfilesChange, save, clear, test } =
    useTranslationSettingsState({ runtime, locale, active, text });
  if (settings === null) return <section><h3>{text.title}</h3><p>{text.preview}</p></section>;
  if (!settings) return <section><h3>{text.title}</h3><p role="status">{message}</p></section>;
  const preferences = settings.preferences;
  const tab = selectedTab ?? providerTab(preferences.active_provider);
  const showDamagedStore = Object.values(settings.keys).every((state) => state === 'unreadable');
  return <section className="speech-settings"><h3>{text.title}</h3>
    <label>{text.provider}<select value={preferences.active_provider} disabled={busy} onChange={(e) => {
      const v = e.target.value; if (isTranslationProvider(v) && v !== preferences.active_provider) {
        setKeys(emptyKeys); setTab(providerTab(v));
        setSettings({ ...settings, preferences: { ...preferences, active_provider: v } });
      }
    }}><option value="disabled">{text.disabled}</option><option value="microsoft">{microsoftTranslation.names[locale]}</option><option value="google">{googleTranslation.names[locale]}</option><option value="deepl">DeepL</option><option value="openai_compatible">{openaiNames[locale]}</option></select></label>
    <Button className="translation-settings-save" disabled={busy} onClick={() => void save()}>{activeProviderButtonLabel(locale)}</Button>
    <SettingsTabs label={text.title} value={tab} disabled={busy} onValueChange={(next) => { setKeys(emptyKeys); setTab(next); }} tabs={[
      { value: 'keyless', label: tabLabels.keyless, content: <>{(['microsoft', 'google'] as const).map((provider) => <KeylessTranslationSettings key={provider} provider={provider} runtime={runtime} locale={locale} preferences={preferences} />)}</> },
      { value: 'deepl', label: 'DeepL', content: <fieldset><legend>DeepL</legend>
      <label>{text.tier}<select value={preferences.deepl.tier} disabled={busy} onChange={(e) => { if (e.target.value === 'free' || e.target.value === 'pro') setSettings({ ...settings, preferences: { ...preferences, deepl: { tier: e.target.value } } }); }}><option value="free">Free</option><option value="pro">Pro</option></select></label>
      <label>{text.key}<Input type="password" value={keys.deepl} autoComplete="off" disabled={busy} onChange={(e) => { setKeys({ ...keys, deepl: e.target.value }); if (e.target.value.endsWith(':fx')) setSettings({ ...settings, preferences: { ...preferences, deepl: { tier: 'free' } } }); }} /></label>
      <p>{text.state}: {text[settings.keys.deepl]}</p>{showDamagedStore && <p role="status">{damagedStore[locale]}</p>}
      <div className="actions"><Button disabled={busy} onClick={() => void save('deepl')}>{text.save}</Button><Button disabled={busy} onClick={() => void clear('deepl')}>{text.clear}</Button><Button disabled={busy} onClick={() => void test('deepl')}>{text.test}</Button></div>
    </fieldset> },
    { value: 'openai', label: tabLabels.openai, content: <fieldset><legend>{openaiNames[locale]}</legend>
      <label>{text.profile}<select value={preferences.openai_compatible.profile_id ?? ''} disabled={busy} onChange={(e) => setSettings({ ...settings, preferences: { ...preferences, openai_compatible: { ...preferences.openai_compatible, profile_id: e.target.value || undefined } } })}><option value="">{text.noProfile}</option>{aiProfiles.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select></label>
      <label>{text.modelOverride}<Input value={preferences.openai_compatible.model_override ?? ''} maxLength={256} disabled={busy} onChange={(e) => setSettings({ ...settings, preferences: { ...preferences, openai_compatible: { ...preferences.openai_compatible, model_override: e.target.value } } })} /></label>
      <p>{text.state}: {text[openaiKeyState(settings, aiProfiles)]}</p>
      <Button variant="outline" disabled={busy} onClick={() => { setKeys(emptyKeys); setTab('profiles'); }}>{tabLabels.manage}</Button>
      <div className="actions"><Button disabled={busy} onClick={() => void save('openai_compatible')}>{text.save}</Button><Button disabled={busy} onClick={() => void test('openai_compatible')}>{text.test}</Button></div>
    </fieldset> },
    { value: 'profiles', label: tabLabels.profiles, content: <AiProviderSettingsSection runtime={runtime} locale={locale} active={active && tab === 'profiles'} onProfilesChange={handleProfilesChange} /> },
    ]} />
    {message && <p role="status">{message}</p>}
  </section>;
}
