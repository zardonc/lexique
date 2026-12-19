import { useState } from 'react';
import type { Locale } from './content';
import type { RuntimeAdapter } from './platform/runtime';
import { dictionaryFailure } from './platform/dictionary';
import resources from './dictionary-resources.json';

const text = {
  zh: { title: '额外词典与例句', open: '查看来源／下载页', notices: '查看随包来源／许可', error: '无法打开来源资源。',
    hint: '核心词典来源与许可已随包提供。其他资源下载后在「已安装词典」导入：仅 MDX，单文件最多 128 MiB，暂不支持 MDD 媒体。请遵守来源授权。',
    groups: { bundled: '随包核心词典与来源', 'fr-en': '法语—英语', 'fr-fr': '法语单语', 'fr-zh': '法语—中文', 'en-zh': '英语—中文', 'en-en': '英语单语', 'fr-sentences': '法语例句', 'fr-synonyms': '法语同近反义', 'en-sentences': '英语例句' } },
  en: { title: 'Additional dictionaries and examples', open: 'View source / download page', notices: 'Open bundled sources / licenses', error: 'Could not open the source resource.',
    hint: 'Core sources and licenses are bundled. Download other resources and import them in Installed dictionaries: MDX only, up to 128 MiB; MDD media are unavailable. Follow the source’s terms.',
    groups: { bundled: 'Bundled core dictionary and sources', 'fr-en': 'French–English', 'fr-fr': 'French monolingual', 'fr-zh': 'French–Chinese', 'en-zh': 'English–Chinese', 'en-en': 'English monolingual', 'fr-sentences': 'French examples', 'fr-synonyms': 'French synonyms and opposites', 'en-sentences': 'English examples' } },
  fr: { title: 'Dictionnaires et exemples supplémentaires', open: 'Voir la source / le téléchargement', notices: 'Ouvrir les sources / licences intégrées', error: 'Impossible d’ouvrir la ressource source.',
    hint: 'Sources et licences de base intégrées. Téléchargez les ressources, puis importez-les dans Dictionnaires installés : MDX uniquement, 128 Mio maximum ; médias MDD indisponibles. Respectez les licences.',
    groups: { bundled: 'Dictionnaire de base et sources intégrées', 'fr-en': 'Français–anglais', 'fr-fr': 'Français monolingue', 'fr-zh': 'Français–chinois', 'en-zh': 'Anglais–chinois', 'en-en': 'Anglais monolingue', 'fr-sentences': 'Exemples français', 'fr-synonyms': 'Synonymes et contraires français', 'en-sentences': 'Exemples anglais' } },
} as const;

export function DictionaryResources({ runtime, locale }: { readonly runtime: RuntimeAdapter; readonly locale: Locale }) {
  const labels = text[locale], [error, setError] = useState('');
  async function open(id: string) {
    setError('');
    try { await runtime.openDictionaryResource(id); }
    catch (cause) { setError(`${labels.error} ${dictionaryFailure(cause).message}`); }
  }
  return <section className="dictionary-resources" aria-label={labels.title}>
    <h3>{labels.title}</h3><p>{labels.hint}</p>
    {error && <p role="alert">{error}</p>}
    {Object.entries(labels.groups).map(([category, title]) => <details key={category} open={category === 'bundled' || category === 'fr-en'}>
      <summary>{title}</summary>
      <ul>{resources.filter((resource) => resource.category === category).map((resource) => <li key={resource.id}>
        <div><strong>{resource.title}</strong> <span className="resource-format">{resource.format}</span></div>
        <p>{resource.detail[locale]}</p>
        <a href={resource.url} target="_blank" rel="noopener noreferrer" aria-label={`${resource.category === 'bundled' ? labels.notices : labels.open}: ${resource.title}`} onClick={(event) => { event.preventDefault(); void open(resource.id); }}>{resource.category === 'bundled' ? labels.notices : labels.open} ↗</a>
      </li>)}</ul>
    </details>)}
  </section>;
}
