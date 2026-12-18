import { useEffect, useState } from 'react';
import { Button } from './components/ui/button';
import { Input } from './components/ui/input';
import { useToast } from './components/ui/toast';
import type { Locale } from './content';
import type { RuntimeAdapter } from './platform/runtime';
import type { AiProviderProfile, AiProviderProfileView } from './platform/translation';
import { translationError } from './translation-errors';

const labels = {
  zh: {
    heading: 'AI 模型提供商（共享 Profiles）', add: '新增 AI 配置', empty: '尚未配置共享 AI 模型提供商。新增后可供在线翻译与 AI 视觉识别复用。',
    name: '配置名称', protocol: '协议', openai: 'OpenAI 兼容', url: '服务地址 (Base URL)', model: '默认模型',
    key: '替换 API 密钥', state: '密钥状态', missing: '未配置', configured: '已配置', unreadable: '无法读取',
    save: '保存配置', clear: '清除密钥', clearLegacy: '清除旧密钥', test: '测试连接（文本）', remove: '删除',
    saved: 'AI 模型提供商配置已保存', cleared: '已清除密钥', success: '文本连接成功', failure: 'AI 配置操作失败', defaultName: '新建 AI 配置',
  },
  en: {
    heading: 'AI model providers (shared profiles)', add: 'Add AI profile', empty: 'No shared AI provider profiles yet. Add one to reuse across online translation and AI vision OCR.',
    name: 'Profile name', protocol: 'Protocol', openai: 'OpenAI-compatible', url: 'Base URL', model: 'Default model',
    key: 'Replace API key', state: 'Key status', missing: 'Missing', configured: 'Configured', unreadable: 'Unreadable',
    save: 'Save profile', clear: 'Clear key', clearLegacy: 'Clear legacy key', test: 'Test connection (text)', remove: 'Delete',
    saved: 'AI provider profile saved', cleared: 'Key cleared', success: 'Text connection successful', failure: 'AI provider operation failed', defaultName: 'New AI profile',
  },
  fr: {
    heading: 'Fournisseurs IA (profils partagés)', add: 'Ajouter un profil IA', empty: 'Aucun profil IA partagé pour le moment. Ajoutez-en un pour la traduction en ligne et la vision IA.',
    name: 'Nom du profil', protocol: 'Protocole', openai: 'Compatible OpenAI', url: 'Adresse (Base URL)', model: 'Modèle par défaut',
    key: 'Remplacer la clé API', state: 'État de la clé', missing: 'Absente', configured: 'Configurée', unreadable: 'Illisible',
    save: 'Enregistrer', clear: 'Effacer la clé', clearLegacy: 'Effacer l’ancienne clé', test: 'Tester la connexion (texte)', remove: 'Supprimer',
    saved: 'Profil IA enregistré', cleared: 'Clé effacée', success: 'Connexion texte réussie', failure: 'Échec du profil IA', defaultName: 'Nouveau profil IA',
  },
} as const;

type Labels = (typeof labels)[Locale];

const LEGACY_PROFILE_ID = 'default-openai';

function isCredentialUnreadable(error: unknown): boolean {
  const raw = (typeof error === 'string' ? error : error instanceof Error ? error.message : '').replace(/^Error: /u, '');
  return raw.split(':', 1)[0] === 'credential_unreadable';
}

function toStoredProfiles(list: readonly AiProviderProfileView[]): readonly AiProviderProfile[] {
  return list.map(({ id, name, protocol, base_url, default_model }) => ({ id, name, protocol, base_url, default_model }));
}

function AiProviderProfileCard({
  profile, draftKey, busy, text, onUpdate, onDraftKey, onSave, onClear, onTest, onRemove,
}: {
  readonly profile: AiProviderProfileView; readonly draftKey: string; readonly busy: boolean; readonly text: Labels;
  readonly onUpdate: (patch: Partial<AiProviderProfileView>) => void; readonly onDraftKey: (value: string) => void;
  readonly onSave: () => void; readonly onClear: () => void; readonly onTest: () => void; readonly onRemove: () => void;
}) {
  return (
    <fieldset data-profile-id={profile.id}>
      <legend>{profile.name || profile.id}</legend>
      <label>{text.name}<Input value={profile.name} maxLength={128} disabled={busy} onChange={(e) => onUpdate({ name: e.target.value })} /></label>
      <label>{text.protocol}<select value={profile.protocol} disabled><option value="openai_compatible">{text.openai}</option></select></label>
      <label>{text.url}<Input value={profile.base_url} maxLength={512} disabled={busy} onChange={(e) => onUpdate({ base_url: e.target.value })} /></label>
      <label>{text.model}<Input value={profile.default_model} maxLength={256} disabled={busy} onChange={(e) => onUpdate({ default_model: e.target.value })} /></label>
      <label>{text.key}<Input type="password" value={draftKey} autoComplete="off" disabled={busy} onChange={(e) => onDraftKey(e.target.value)} /></label>
      <p>{text.state}: {text[profile.api_key_state]}</p>
      <div className="actions">
        <Button disabled={busy} onClick={onSave}>{text.save}</Button>
        <Button disabled={busy} onClick={onClear}>{text.clear}</Button>
        <Button disabled={busy} onClick={onTest}>{text.test}</Button>
        <Button disabled={busy} onClick={onRemove}>{text.remove}</Button>
      </div>
    </fieldset>
  );
}

async function deletePersistedProfile(runtime: RuntimeAdapter, id: string): Promise<readonly AiProviderProfileView[] | 'local' | null> {
  const current = await runtime.aiProviderSettings();
  if (!current) return null;
  if (!current.profiles.some((p) => p.id === id)) return 'local';
  await runtime.aiProviderClearKey(id);
  const next = await runtime.aiProviderSettings({ profiles: toStoredProfiles(current.profiles.filter((p) => p.id !== id)) });
  return next ? next.profiles : null;
}

function useAiProviderActions(opts: {
  readonly runtime: RuntimeAdapter; readonly locale: Locale; readonly text: Labels;
  readonly profiles: readonly AiProviderProfileView[] | null;
  readonly draftKeys: Readonly<Record<string, string>>;
  readonly setProfiles: React.Dispatch<React.SetStateAction<readonly AiProviderProfileView[] | null>>;
  readonly setLegacyUnreadable: React.Dispatch<React.SetStateAction<boolean>>;
  readonly setDraftKeys: React.Dispatch<React.SetStateAction<Readonly<Record<string, string>>>>;
  readonly onProfilesChange: (profiles: readonly AiProviderProfileView[], mutated?: boolean) => void;
}) {
  const { runtime, locale, text, profiles, draftKeys, setProfiles, setLegacyUnreadable, setDraftKeys, onProfilesChange } = opts;
  const notify = useToast();
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState('');
  async function run(task: () => Promise<void>) {
    setBusy(true); setMessage('');
    try { await task(); } catch (error: unknown) { setMessage(`${text.failure}: ${translationError(locale, error)}`); } finally { setBusy(false); }
  }
  const applyLoaded = (next: readonly AiProviderProfileView[]) => {
    setProfiles(next); setLegacyUnreadable(false); onProfilesChange(next, true);
  };
  const save = (id: string) => void run(async () => {
    if (!profiles) return;
    const key = draftKeys[id];
    const next = await runtime.aiProviderSettings({ profiles: toStoredProfiles(profiles) }, key ? { profile_id: id, key } : undefined);
    if (next) { applyLoaded(next.profiles); setDraftKeys((c) => ({ ...c, [id]: '' })); notify(text.saved); }
  });
  const remove = (id: string) => void run(async () => {
    if (!profiles) return;
    const saved = await deletePersistedProfile(runtime, id);
    if (saved === null) return;
    if (saved !== 'local') { setLegacyUnreadable(false); onProfilesChange(saved, true); notify(text.saved); }
    setProfiles((c) => c?.filter((p) => p.id !== id) ?? c);
    setDraftKeys((c) => Object.fromEntries(Object.entries(c).filter(([key]) => key !== id)));
  });
  const clear = (id: string) => void run(async () => {
    await runtime.aiProviderClearKey(id);
    const next = await runtime.aiProviderSettings();
    if (next) applyLoaded(next.profiles);
    setDraftKeys((c) => ({ ...c, [id]: '' })); notify(text.cleared);
  });
  const test = (profile: AiProviderProfileView) => void run(async () => {
    const { id, name, protocol, base_url, default_model } = profile;
    const result = await runtime.aiProviderTestText({ id, name, protocol, base_url, default_model }, draftKeys[id] || undefined);
    setMessage(`${text.success}: ${result.host} · ${result.elapsed_ms} ms`);
  });
  return { busy, message, setMessage, save, remove, clear, test };
}

export function AiProviderSettingsSection({ runtime, locale, active = true, onProfilesChange }: {
  readonly runtime: RuntimeAdapter; readonly locale: Locale; readonly active?: boolean;
  readonly onProfilesChange: (profiles: readonly AiProviderProfileView[], mutated?: boolean) => void;
}) {
  const text = labels[locale];
  const [profiles, setProfiles] = useState<readonly AiProviderProfileView[] | null>(null);
  const [legacyUnreadable, setLegacyUnreadable] = useState(false);
  const [draftKeys, setDraftKeys] = useState<Readonly<Record<string, string>>>({});
  const actions = useAiProviderActions({
    runtime, locale, text, profiles, draftKeys, setProfiles, setLegacyUnreadable, setDraftKeys, onProfilesChange,
  });
  useEffect(() => {
    if (!active) setDraftKeys({});
  }, [active]);
  useEffect(() => {
    let mounted = true;
    void runtime.aiProviderSettings().then((value) => {
      if (!mounted) return;
      const list = value?.profiles ?? [];
      setLegacyUnreadable(false);
      setProfiles(list); onProfilesChange(list, false);
    }).catch((error: unknown) => {
      if (!mounted) return;
      setLegacyUnreadable(isCredentialUnreadable(error));
      actions.setMessage(`${text.failure}: ${translationError(locale, error)}`);
    });
    return () => { mounted = false; setDraftKeys({}); };
  }, [runtime, locale, text.failure, onProfilesChange]);
  if (!profiles && !legacyUnreadable) return actions.message ? <p role="status">{actions.message}</p> : null;
  const list = profiles ?? [];
  const add = () => setProfiles((c) => [...(c ?? []), { id: `ai-${Date.now().toString(36)}`, name: text.defaultName, protocol: 'openai_compatible', base_url: '', default_model: '', api_key_state: 'missing' }]);
  return (
    <div className="ai-provider-settings" data-testid="ai-provider-profiles">
      <div className="actions">
        <h4>{text.heading}</h4>
        <Button disabled={actions.busy} onClick={add}>{text.add}</Button>
        {legacyUnreadable && <Button disabled={actions.busy} onClick={() => actions.clear(LEGACY_PROFILE_ID)}>{text.clearLegacy}</Button>}
      </div>
      {profiles !== null && list.length === 0 ? <p>{text.empty}</p> : list.map((profile) => (
        <AiProviderProfileCard key={profile.id} profile={profile} draftKey={draftKeys[profile.id] ?? ''} busy={actions.busy} text={text}
          onUpdate={(patch) => setProfiles((c) => c?.map((p) => (p.id === profile.id ? { ...p, ...patch } : p)) ?? c)}
          onDraftKey={(v) => setDraftKeys((c) => ({ ...c, [profile.id]: v }))}
          onSave={() => actions.save(profile.id)} onClear={() => actions.clear(profile.id)}
          onTest={() => actions.test(profile)} onRemove={() => actions.remove(profile.id)} />
      ))}
      {actions.message && <p role="status">{actions.message}</p>}
    </div>
  );
}
