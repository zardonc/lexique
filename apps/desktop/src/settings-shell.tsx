import { useState, type ReactNode } from 'react';
import type { Locale, Messages } from './content';
import type { RuntimeAdapter } from './platform/runtime';
import type { useInterfacePreferences } from './use-interface-preferences';
import { Tabs, TabsContent, TabsList, TabsTrigger } from './components/ui/tabs';
import { InterfaceSettings } from './interface-settings';
import { SpeechSettings } from './speech-settings';
import { TranslationSettingsPanel } from './translation-settings';
import { ReviewSettingsPanel } from './review-settings';
import { SelectionSettings } from './selection-settings';
import { OcrSettingsPanel } from './ocr-settings';
import { DictionarySettings } from './dictionary-settings';
import { DictionaryResources } from './dictionary-resources';
import { CefrSettingsPanel } from './cefr';
import { syncMessages } from './sync-content';
import { SettingsTabs } from './settings-tabs';

const groups = ['interface', 'dictionaries', 'speech', 'review', 'shortcuts', 'ocr', 'services', 'backup', 'sync'] as const;
const dictionaryTabs = {
  zh: { dictionaries: '已安装词典', cefr: '词汇等级', resources: '词典资源' },
  en: { dictionaries: 'Installed dictionaries', cefr: 'Vocabulary levels', resources: 'Dictionary resources' },
  fr: { dictionaries: 'Dictionnaires installés', cefr: 'Niveaux de vocabulaire', resources: 'Ressources' },
} as const;

interface SettingsShellProps {
  readonly runtime: RuntimeAdapter; readonly locale: Locale; readonly text: Messages;
  readonly preferences: ReturnType<typeof useInterfacePreferences>; readonly backup: ReactNode; readonly sync: ReactNode;
  readonly visible: boolean; readonly disabled: boolean; readonly group: string; readonly onGroup: (value: string) => void;
}

export function SettingsShell({ runtime, locale, text, preferences, backup, sync, visible, disabled, group, onGroup }: SettingsShellProps) {
  const [visited, setVisited] = useState<readonly string[]>([]);
  const [dictionaryTab, setDictionaryTab] = useState('dictionaries');
  const dictLabels = dictionaryTabs[locale];
  function changeGroup(next: string) {
    setVisited((current) => [...new Set([...current, group, next])]);
    onGroup(next);
  }
  const panels = [<InterfaceSettings text={text} preferences={preferences} />,
    <SettingsTabs label={text.settingsGroups[1]} value={dictionaryTab} onValueChange={setDictionaryTab} disabled={disabled} tabs={[
      { value: 'dictionaries', label: dictLabels.dictionaries, content: <DictionarySettings runtime={runtime} locale={locale} /> },
      { value: 'cefr', label: dictLabels.cefr, content: <CefrSettingsPanel runtime={runtime} locale={locale} /> },
      { value: 'resources', label: dictLabels.resources, content: <DictionaryResources runtime={runtime} locale={locale} /> },
    ]} />,
    <SpeechSettings runtime={runtime} locale={locale} />, <ReviewSettingsPanel runtime={runtime} locale={locale} />,
    <><SelectionSettings runtime={runtime} locale={locale} /><SelectionSettings runtime={runtime} locale={locale} ocr /></>,
    <OcrSettingsPanel runtime={runtime} locale={locale} active={visible && group === 'ocr'} />,
    <TranslationSettingsPanel runtime={runtime} locale={locale} active={visible && group === 'services'} />, backup, sync];
  return <Tabs className={visible ? 'settings-layout' : undefined} value={group} onValueChange={changeGroup} orientation="vertical">
    <TabsList hidden={!visible} className="settings-menu" aria-label={text.modules[7]}>{groups.map((value, index) =>
      <TabsTrigger key={value} value={value} disabled={disabled} data-settings-group={value}>{value === 'sync' ? syncMessages[locale].title : text.settingsGroups[index]}</TabsTrigger>)}</TabsList>
    <div onClick={(event) => {
      const label = event.target instanceof Element ? event.target.closest('label') : null;
      if (label?.control instanceof HTMLSelectElement && !label.control.contains(event.target as Node)) event.preventDefault();
    }}>{groups.map((value, index) => {
      const active = visible && group === value, background = value === 'backup';
      return <TabsContent key={value} value={value} forceMount role={background && !active ? undefined : 'tabpanel'}
        tabIndex={active ? 0 : -1} hidden={!background && !active} className="settings-pane lx-enter">
        {background ? backup : visible && (active || visited.includes(value)) && <fieldset className="backup-controls" disabled={disabled}>{panels[index]}</fieldset>}
      </TabsContent>;
    })}</div>
  </Tabs>;
}
