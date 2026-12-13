import { useEffect, useRef, useState } from 'react';
import type { Locale } from './content';
import type { DictionaryLookup } from './platform/dictionary';
import type { RuntimeAdapter } from './platform/runtime';
import { errorMessage } from './platform/vocabulary';
import { Button } from './components/ui/button';

const messages = {
  zh: { title: '最近查询', empty: '还没有最近查询记录。', failed: '最近查询记录读取或保存失败', retry: '重试' },
  en: { title: 'Recent lookups', empty: 'No recent lookups yet.', failed: 'Could not read or save recent lookups', retry: 'Retry' },
  fr: { title: 'Recherches récentes', empty: 'Aucune recherche récente.', failed: 'Impossible de lire ou enregistrer les recherches récentes', retry: 'Réessayer' },
};

export function useRecentLookups(runtime: RuntimeAdapter, result?: DictionaryLookup | null) {
  const [headwords, setHeadwords] = useState<readonly string[]>([]);
  const [error, setError] = useState('');
  const [retry, setRetry] = useState(0);
  const queue = useRef(Promise.resolve());
  useEffect(() => {
    let cancelled = false;
    const headword = result?.entries[0]?.key;
    queue.current = queue.current.then(async () => {
      // Persist displayed headwords even when this view has changed or unmounted.
      try {
        const values = await runtime.recentLookups(headword);
        if (!cancelled) { setHeadwords(values); setError(''); }
      } catch (cause) { if (!cancelled) setError(errorMessage(cause)); }
    });
    return () => { cancelled = true; };
  }, [runtime, result, retry]);
  return { headwords, error, retry: () => setRetry((value) => value + 1) };
}

export function RecentLookups({ history, locale, onSelect }: {
  readonly history: ReturnType<typeof useRecentLookups>; readonly locale: Locale;
  readonly onSelect: (headword: string) => void;
}) {
  const text = messages[locale];
  return <section className="recent-lookups" aria-label={text.title}>
    <h3>{text.title}</h3>
    {history.error && <p role="alert">{text.failed}: {history.error} <Button variant="outline" onClick={history.retry}>{text.retry}</Button></p>}
    {!history.error && !history.headwords.length && <p>{text.empty}</p>}
    <ol>{history.headwords.map((headword) => <li key={headword}>
      <Button variant="ghost" lang="fr" onClick={() => onSelect(headword)}>{headword}</Button>
    </li>)}</ol>
  </section>;
}
