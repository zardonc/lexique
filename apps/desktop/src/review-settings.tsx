import { Input } from './components/ui/input';
import { Button } from './components/ui/button';
import { useToast } from './components/ui/toast';
import { useEffect, useState } from 'react';
import type { Locale } from './content';
import type { ReviewSettings, RuntimeAdapter } from './platform/runtime';
import { errorMessage } from './platform/vocabulary';
import { notebookMessages } from './notebook-content';
import type { NotebookText } from './notebook-content';
import { Dialog, DialogContent, DialogTitle } from './components/ui/dialog';

const messages = {
  zh: { title: '复习设置', daily: '每日限额', retention: '目标保持率 (%)', newLimit: '每日新卡上限', reviewLimit: '每日复习卡上限', ignore: '新卡不受复习上限限制', save: '保存复习设置', saved: '已保存', loading: '正在读取设置', preview: '浏览器预览无法保存复习设置。', error: '复习设置失败', retry: '重新读取' },
  en: { title: 'Review settings', daily: 'Daily limits', retention: 'Target retention (%)', newLimit: 'New cards/day', reviewLimit: 'Maximum reviews/day', ignore: 'New cards ignore review limit', save: 'Save review settings', saved: 'Saved', loading: 'Loading settings', preview: 'Review settings are unavailable in browser preview.', error: 'Review settings failed', retry: 'Reload' },
  fr: { title: 'Réglages de révision', daily: 'Limites quotidiennes', retention: 'Rétention cible (%)', newLimit: 'Nouvelles cartes par jour', reviewLimit: 'Révisions maximum par jour', ignore: 'Les nouvelles cartes ignorent la limite de révision', save: 'Enregistrer les réglages', saved: 'Enregistré', loading: 'Chargement des réglages', preview: 'Les réglages ne sont pas disponibles dans l’aperçu web.', error: 'Échec des réglages', retry: 'Recharger' },
} as const;

const autoLabels = { zh: '今后收藏自动加入复习', en: 'Automatically add future saved words to review', fr: 'Ajouter automatiquement les nouveaux mots aux révisions' } as const;

interface SettingsNavigation { readonly pending: boolean; readonly finish: (leave: boolean) => void }

function LeaveSettings({ navigation, saving, valid, save, discard, error, errorLabel, text }: {
  readonly navigation?: SettingsNavigation; readonly saving: boolean; readonly valid: boolean; readonly save: () => Promise<boolean>;
  readonly discard: () => void; readonly error: string; readonly errorLabel: string; readonly text: NotebookText;
}) {
  if (!navigation) return null;
  return <Dialog open={navigation.pending} onOpenChange={(open) => { if (!open && !saving) navigation.finish(false); }}><DialogContent>
    <DialogTitle>{text.leave}</DialogTitle><div className="actions">
      <Button disabled={saving || !valid} onClick={() => { void save().then((saved) => { if (saved) navigation.finish(true); }); }}>{text.saveLeave}</Button>
      <Button disabled={saving} onClick={() => { discard(); navigation.finish(true); }}>{text.discard}</Button>
      <Button disabled={saving} onClick={() => navigation.finish(false)}>{text.stay}</Button>
    </div>{error && <p role="alert">{errorLabel}: {error}</p>}
  </DialogContent></Dialog>;
}

function AutoEnroll({ runtime, locale }: { readonly runtime: RuntimeAdapter; readonly locale: Locale }) {
  const notify = useToast();
  const [value, setValue] = useState<boolean | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    let active = true;
    void runtime.reviewAutoEnroll().then((result) => { if (active) setValue(result); })
      .catch((cause: unknown) => { if (active) setError(errorMessage(cause)); });
    return () => { active = false; };
  }, [runtime]);
  async function update(enabled: boolean) {
    setBusy(true); setError('');
    try { const result = await runtime.reviewAutoEnroll(enabled); if (result === null) throw new Error(messages[locale].preview); setValue(result); notify(messages[locale].saved); }
    catch (cause) { setError(errorMessage(cause)); }
    finally { setBusy(false); }
  }
  return <><label><input type="checkbox" checked={value ?? false} disabled={value === null || busy}
    onChange={(event) => { void update(event.target.checked); }} />{autoLabels[locale]}</label>
    {error && <p role="alert">{messages[locale].error}: {error}</p>}</>;
}

export function ReviewSettingsPanel({ runtime, locale, onDirty, navigation }: { readonly runtime: RuntimeAdapter; readonly locale: Locale; readonly onDirty?: (dirty: boolean) => void;
  readonly navigation?: SettingsNavigation }) {
  const text = messages[locale], notify = useToast();
  const [settings, setSettings] = useState<ReviewSettings | null>(null);
  const [saved, setSaved] = useState<ReviewSettings | null>(null);
  useEffect(() => { onDirty?.(JSON.stringify(settings) !== JSON.stringify(saved)); return () => onDirty?.(false); }, [settings, saved, onDirty]);
  const [status, setStatus] = useState<'loading' | 'ready' | 'saving' | 'preview' | 'error'>('loading');
  const [error, setError] = useState('');
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let active = true;
    void runtime.reviewSettings().then((value) => { if (active) { setSettings(value); setSaved(value); setStatus(value ? 'ready' : 'preview'); } })
      .catch((cause: unknown) => { if (active) { setError(errorMessage(cause)); setStatus('error'); } });
    return () => { active = false; };
  }, [runtime, attempt]);
  async function save() {
    if (!settings || !valid) return false;
    setStatus('saving'); setError('');
    try { const value = await runtime.reviewSettings(settings); setSettings(value); setSaved(value); setStatus(value ? 'ready' : 'preview'); if (value) notify(text.saved); return value !== null; }
    catch (cause) { setError(errorMessage(cause)); setStatus('error'); return false; }
  }
  const fields = [['retention_percent', text.retention, 70, 99], ['new_limit', text.newLimit, 0, 1_000_000], ['review_limit', text.reviewLimit, 0, 1_000_000]] as const;
  const valid = settings !== null && fields.every(([key, , min, max]) => Number.isInteger(settings[key]) && settings[key] >= min && settings[key] <= max);
  return <section className="speech-settings" aria-labelledby="review-settings-title">
    <h3 id="review-settings-title">{text.title}</h3>
    <AutoEnroll runtime={runtime} locale={locale} />
    {settings && <><h4>{text.daily}</h4><div className="speech-options">{fields.filter(([key]) => key !== 'retention_percent').map(([key, label, min, max]) => <label key={key}>{label}
      <Input type="number" min={min} max={max} step={1} value={settings[key]} disabled={status === 'saving'}
        onChange={(event) => { const value = event.currentTarget.valueAsNumber; setSettings({ ...settings, [key]: value }); setStatus('ready'); }} />
    </label>)}</div><label><input type="checkbox" checked={settings.new_cards_ignore_review_limit} disabled={status === 'saving'}
      onChange={(event) => { setSettings({ ...settings, new_cards_ignore_review_limit: event.currentTarget.checked }); setStatus('ready'); }} />{text.ignore}</label>
    <div className="speech-options"><label>{text.retention}<Input type="number" min={70} max={99} step={1} value={settings.retention_percent} disabled={status === 'saving'}
      onChange={(event) => { setSettings({ ...settings, retention_percent: event.currentTarget.valueAsNumber }); setStatus('ready'); }} /></label></div>
    <div className="actions"><Button disabled={status === 'saving' || !valid} onClick={() => void save()}>{text.save}</Button></div></>}
    <p role="status">{status === 'loading' || status === 'saving' ? text.loading : status === 'preview' ? text.preview : ''}</p>
    {error && <div role="alert">{text.error}: {error}{!settings && <Button onClick={() => { setError(''); setStatus('loading'); setAttempt((value) => value + 1); }}>{text.retry}</Button>}</div>}
    <LeaveSettings navigation={navigation} saving={status === 'saving'} valid={valid} save={save}
      discard={() => { setSettings(saved); setError(''); }} error={error} errorLabel={text.error} text={notebookMessages[locale]} />
  </section>;
}
