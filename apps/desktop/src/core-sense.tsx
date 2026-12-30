import type { CoreContent, CoreSense } from './platform/dictionary';
import { digestMeaning } from './platform/vocabulary';
import type { DigestEntry } from './platform/vocabulary';
import { useMemo } from 'react';
import { CefrBadge, useCefr } from './cefr';
import type { RuntimeAdapter } from './platform/runtime';

const baseCoreMessages = {
  en: { definitionFr: 'French definition', ipa: 'IPA', meaningEn: 'English meaning', meaningZh: 'Chinese meaning', usage: 'Usage', sourceSpelling: 'Source spelling',
    sources: 'Field sources', source: 'Source', version: 'Version', attribution: 'Attribution', license: 'Licence',
    sourceUrl: 'Source link', licenseUrl: 'Licence link', span: 'Source span', modification: 'Modifications',
    pos: { AUX: 'Auxiliary', NOM: 'Noun', VER: 'Verb', ADV: 'Adverb', ADJ: 'Adjective', ONO: 'Interjection / onomatopoeia',
      'PRO:per': 'Personal pronoun', 'PRE': 'Preposition', 'ART:def': 'Definite article', 'CON': 'Conjunction', 'ADJ:num': 'Numeral adjective', 'ART:ind': 'Indefinite article', 'PRO:ind': 'Indefinite pronoun', 'PRO:int': 'Interrogative pronoun', 'PRO:rel': 'Relative pronoun', 'PRO:dem': 'Demonstrative pronoun', 'ADJ:ind': 'Indefinite adjective', 'ADJ:dem': 'Demonstrative adjective', 'ADJ:pos': 'Possessive adjective', 'ADJ:int': 'Interrogative adjective', 'PRO:pos': 'Possessive pronoun' } },
  fr: { definitionFr: 'Définition française', ipa: 'API', meaningEn: 'Sens anglais', meaningZh: 'Sens chinois', usage: 'Usage', sourceSpelling: 'Graphie de la source',
    sources: 'Sources des champs', source: 'Source', version: 'Version', attribution: 'Attribution', license: 'Licence',
    sourceUrl: 'Lien de source', licenseUrl: 'Lien de licence', span: 'Passage source', modification: 'Modifications',
    pos: { AUX: 'Auxiliaire', NOM: 'Nom', VER: 'Verbe', ADV: 'Adverbe', ADJ: 'Adjectif', ONO: 'Interjection / onomatopée',
      'PRO:per': 'Pronom personnel', 'PRE': 'Préposition', 'ART:def': 'Article défini', 'CON': 'Conjonction', 'ADJ:num': 'Adjectif numéral', 'ART:ind': 'Article indéfini', 'PRO:ind': 'Pronom indéfini', 'PRO:int': 'Pronom interrogatif', 'PRO:rel': 'Pronom relatif', 'PRO:dem': 'Pronom démonstratif', 'ADJ:ind': 'Adjectif indéfini', 'ADJ:dem': 'Adjectif démonstratif', 'ADJ:pos': 'Adjectif possessif', 'ADJ:int': 'Adjectif interrogatif', 'PRO:pos': 'Pronom possessif' } },
  zh: { definitionFr: '法语定义', ipa: '国际音标', meaningEn: '英语译义', meaningZh: '中文译义', usage: '用法', sourceSpelling: '来源拼写',
    sources: '字段来源', source: '来源', version: '版本', attribution: '署名', license: '许可',
    sourceUrl: '来源链接', licenseUrl: '许可链接', span: '来源片段', modification: '修改说明',
    pos: { AUX: '助动词', NOM: '名词', VER: '动词', ADV: '副词', ADJ: '形容词', ONO: '感叹词／拟声词',
      'PRO:per': '人称代词', 'PRE': '介词', 'ART:def': '定冠词', 'CON': '连词', 'ADJ:num': '数词形容词', 'ART:ind': '不定冠词', 'PRO:ind': '不定代词', 'PRO:int': '疑问代词', 'PRO:rel': '关系代词', 'PRO:dem': '指示代词', 'ADJ:ind': '不定形容词', 'ADJ:dem': '指示形容词', 'ADJ:pos': '物主形容词', 'ADJ:int': '疑问形容词', 'PRO:pos': '物主代词' } },
} as const;
export const coreMessages = {
  en: { ...baseCoreMessages.en, gender: 'Noun gender', genders: { m: 'Masculine', f: 'Feminine', mf: 'Masculine or feminine' }, cefrError: 'Could not load CEFR grades', retry: 'Retry', examples: 'Examples', noExamples: 'No example available', unknownLevel: 'CEFR level unknown', levelSource: 'CEFR source' },
  fr: { ...baseCoreMessages.fr, gender: 'Genre du nom', genders: { m: 'Masculin', f: 'Féminin', mf: 'Masculin ou féminin' }, cefrError: 'Impossible de lire les niveaux CECR', retry: 'Réessayer', examples: 'Exemples', noExamples: 'Aucun exemple disponible', unknownLevel: 'Niveau CECR inconnu', levelSource: 'Source CECR' },
  zh: { ...baseCoreMessages.zh, gender: '名词性别', genders: { m: '阳性', f: '阴性', mf: '阴阳同形' }, cefrError: '无法读取 CEFR 分级', retry: '重试', examples: '例句', noExamples: '暂无例句', unknownLevel: 'CEFR 等级未知', levelSource: 'CEFR 来源' },
} as const;
type CoreText = (typeof coreMessages)[keyof typeof coreMessages];

export function digestLabel(entry: DigestEntry | undefined, missing: string) {
  if (!entry) return missing;
  const meaning = digestMeaning(entry) || missing;
  return entry.core ? `${entry.core.pos}${entry.core.gender ? ` · ${entry.core.gender}` : ''} · ${meaning}` : meaning;
}

function CoreFieldSource({ source, label, text }: {
  readonly source: CoreSense['field_sources']['definition_fr']; readonly label: string; readonly text: CoreText;
}) {
  return <section className="core-field-source"><h5>{label}</h5><dl>
    <dt>{text.source}</dt><dd>{source.title}</dd>
    <dt>{text.version}</dt><dd>{source.version}</dd>
    <dt>{text.attribution}</dt><dd>{source.attribution}</dd>
    <dt>{text.license}</dt><dd>{source.license}</dd>
    <dt>{text.sourceUrl}</dt><dd>{source.source_url}</dd>
    <dt>{text.licenseUrl}</dt><dd>{source.license_url}</dd>
    <dt>{text.span}</dt><dd>{source.span}</dd>
    <dt>{text.modification}</dt><dd>{source.modification}</dd>
  </dl></section>;
}

function CoreSenseHeading({ sense, content, text, runtime }: {
  readonly sense: CoreSense; readonly content?: CoreContent; readonly text: CoreText; readonly runtime?: RuntimeAdapter;
}) {
  const queries = useMemo(() => [{ key: sense.headword, sense: { sense_id: sense.sense_id, pos: sense.pos, source_headword: sense.source_headword } }], [sense]);
  const cefr = useCefr(runtime, queries);
  const level = resolveLevel(cefr, content);
  const source = cefr.lookup?.imported ? undefined : content?.level?.source.title;
  return <><h4>{text.pos[sense.pos]} ({sense.pos}) <CefrBadge level={level} source={source} />
      {content && !level && !cefr.error && <small>{text.unknownLevel}</small>}</h4>
    {cefr.error && <p role="alert">{text.cefrError}: {cefr.error} <button onClick={cefr.retry}>{text.retry}</button></p>}</>;
}

function resolveLevel(cefr: ReturnType<typeof useCefr>, content?: CoreContent) {
  if (cefr.error) return undefined;
  if (cefr.lookup?.imported) return cefr.lookup.entries[0]?.level;
  return cefr.lookup?.entries[0]?.level ?? content?.level?.value;
}

function CoreExamples({ content, text }: { readonly content?: CoreContent; readonly text: CoreText }) {
  if (!content) return null;
  return <section className="core-examples" aria-label={text.examples}><h5>{text.examples}</h5>
    {content.examples.length ? content.examples.map((example) => <CoreExampleText key={example.fr} example={example} />)
      : <p>{text.noExamples}</p>}</section>;
}

function CoreExampleText({ example }: { readonly example: CoreContent['examples'][number] }) {
  return <div className="core-example"><p lang="fr">{example.fr}</p>
    {example.zh && <p lang="zh">{example.zh}</p>}{example.en && <p lang="en">{example.en}</p>}</div>;
}

function CoreContentSources({ content, text }: { readonly content?: CoreContent; readonly text: CoreText }) {
  if (!content) return null;
  return <>{content.level && <CoreFieldSource source={content.level.source} label={text.levelSource} text={text} />}
    {content.examples.map((example) => <CoreFieldSource key={example.fr} source={example.source} label={`${text.examples}: ${example.fr}`} text={text} />)}</>;
}

export function CoreSenseContent({ sense, content, text, runtime, compact = false }: {
  readonly sense: CoreSense; readonly content?: CoreContent; readonly text: CoreText; readonly runtime?: RuntimeAdapter; readonly compact?: boolean;
}) {
  const pos = `${text.pos[sense.pos]} (${sense.pos})`;
  return <section className="core-sense" aria-label={pos} data-sense-id={sense.sense_id} data-pos={sense.pos}>
    <CoreSenseHeading sense={sense} content={content} text={text} runtime={runtime} /><dl>
      {sense.gender && <><dt>{text.gender}</dt><dd>{text.genders[sense.gender]} ({sense.gender})</dd></>}
      {compact ? <><dt>{text.meaningZh}</dt><dd lang="zh">{sense.meaning_zh}</dd>
        <dt>{text.definitionFr}</dt><dd lang="fr">{sense.definition_fr}</dd></> : <>
      <dt>{text.definitionFr}</dt><dd lang="fr">{sense.definition_fr}</dd>
      <dt>{text.ipa}</dt><dd lang="und">{sense.ipa}</dd>
      <dt>{text.meaningEn}</dt><dd lang="en">{sense.meaning_en}</dd>
      <dt>{text.meaningZh}</dt><dd lang="zh">{sense.meaning_zh}</dd>
      <dt>{text.usage}</dt><dd lang="en">{sense.usage}</dd>
      {sense.source_headword !== sense.headword && <><dt>{text.sourceSpelling}</dt><dd lang="fr">{sense.source_headword}</dd></>}
      </>}
    </dl>
    {!compact && <CoreExamples content={content} text={text} />}
    {!compact && <details className="core-sources"><summary>{text.sources}</summary>
      <CoreContentSources content={content} text={text} />
      {([['definition_fr', text.definitionFr], ['ipa', text.ipa], ['meaning_en', text.meaningEn], ['meaning_zh', text.meaningZh]] as const)
        .map(([field, label]) => <CoreFieldSource key={field} source={sense.field_sources[field]} label={label} text={text} />)}
      {sense.field_sources.gender && <CoreFieldSource source={sense.field_sources.gender} label={text.gender} text={text} />}
    </details>}
  </section>;
}
