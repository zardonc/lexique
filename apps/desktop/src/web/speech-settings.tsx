import { useEffect, useState } from 'react';
import type { Locale } from '../content';
import type { BrowserSpeech, BrowserSpeechPreference } from './speech';

export const speechLabels = {
  zh: { enable: '启用浏览器法语语音', voice: '法语声音', source: '浏览器系统语音', deferred: '听音卡暂缓（保留进度和主动暂停状态）',
    absent: '没有可用的法语声音', unsupported: '此浏览器不支持系统语音', loading: '正在读取本机语音设置', local: '仅此浏览器',
    queued: '等待语音实际开始', playing: '语音已开始', ended: '语音播放结束', cancel: '取消播放', denied: '浏览器或系统拒绝播放权限', error: '语音播放失败' },
  en: { enable: 'Enable browser French speech', voice: 'French voice', source: 'Browser system speech', deferred: 'Listening cards deferred (progress and user pause retained)',
    absent: 'No French voice available', unsupported: 'System speech is unsupported in this browser', loading: 'Loading local speech settings', local: 'This browser only',
    queued: 'Waiting for speech to start', playing: 'Speech started', ended: 'Speech ended', cancel: 'Cancel playback', denied: 'Browser or system denied playback permission', error: 'Speech playback failed' },
  fr: { enable: 'Activer la voix française du navigateur', voice: 'Voix française', source: 'Voix système du navigateur', deferred: 'Cartes audio différées (progression et pause conservées)',
    absent: 'Aucune voix française disponible', unsupported: 'Voix système non prise en charge par ce navigateur', loading: 'Chargement des paramètres vocaux locaux', local: 'Ce navigateur uniquement',
    queued: 'En attente du début de la voix', playing: 'Lecture commencée', ended: 'Lecture terminée', cancel: 'Annuler la lecture', denied: 'Lecture refusée par le navigateur ou le système', error: 'Échec de la lecture vocale' },
};

export function useBrowserSpeech(speech: BrowserSpeech) {
  const [state, setState] = useState(speech.snapshot);
  useEffect(() => { setState(speech.snapshot()); return speech.subscribe(() => setState(speech.snapshot())); }, [speech]);
  return state;
}

export function WebSpeechStatus({ speech, locale }: { readonly speech: BrowserSpeech; readonly locale: Locale }) {
  const state = useBrowserSpeech(speech), text = speechLabels[locale], voice = speech.selected();
  return <div data-testid="web-speech-status"><p role="status">{text.source}: {!state.ready ? text.loading : !state.supported ? text.unsupported
    : voice ? `${voice.name} (${voice.lang})` : text.absent}{!speech.canQueue() && ` · ${text.deferred}`}</p>
    {state.error && <p role="alert">{state.error === 'not-allowed' ? text.denied : text.error}: {state.error}</p>}</div>;
}

export function WebSpeechSettings({ speech, locale }: { readonly speech: BrowserSpeech; readonly locale: Locale }) {
  const state = useBrowserSpeech(speech), text = speechLabels[locale], [busy, setBusy] = useState(false);
  async function choose(value: BrowserSpeechPreference) {
    setBusy(true);
    try { await speech.choose(value); } catch { /* The speech status displays the retained error. */ }
    finally { setBusy(false); }
  }
  return <section><label><input type="checkbox" checked={state.enabled} disabled={!state.ready || busy}
    onChange={(event) => { void choose({ enabled: event.target.checked, voice: state.voice }); }} />{text.enable}</label><p>{text.local}</p>
    <label>{text.voice}<select value={speech.selected()?.voiceURI ?? ''} disabled={!state.ready || !state.voices.length || busy}
      onChange={(event) => { void choose({ enabled: state.enabled, voice: event.target.value }); }}>
      {!state.voices.length && <option value="">{text.absent}</option>}
      {state.voices.map((voice) => <option key={voice.voiceURI} value={voice.voiceURI}>{voice.name} ({voice.lang})</option>)}
    </select></label><WebSpeechStatus speech={speech} locale={locale} /></section>;
}
