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

const groups = ['interface', 'dictionaries', 'speech', 'review', 'shortcuts', 'ocr', 'services', 'backup', 'sync'] as const;

interface SettingsShellProps {
  readonly runtime: RuntimeAdapter; readonly locale: Locale; readonly text: Messages;
  readonly preferences: ReturnType<typeof useInterfacePreferences>; readonly backup: ReactNode; readonly sync: ReactNode;
  readonly visible: boolean; readonly disabled: boolean; readonly group: string; readonly onGroup: (value: string) => void;
}

export function SettingsShell({ runtime, locale, text, preferences, backup, sync, visible, disabled, group, onGroup }: SettingsShellProps) {
  const [visited, setVisited] = useState<readonly string[]>([]);
  function changeGroup(next: string) {
    setVisited((current) => [...new Set([...current, group, next])]);
    onGroup(next);
  }
  const panels = [<InterfaceSettings text={text} preferences={preferences} />,
    <><DictionarySettings runtime={runtime} locale={locale} /><CefrSettingsPanel runtime={runtime} locale={locale} /><DictionaryResources runtime={runtime} locale={locale} /></>,
    <SpeechSettings runtime={runtime} locale={locale} />, <ReviewSettingsPanel runtime={runtime} locale={locale} />,
    <><SelectionSettings runtime={runtime} locale={locale} /><SelectionSettings runtime={runtime} locale={locale} ocr /></>,
    <OcrSettingsPanel runtime={runtime} locale={locale} active={visible && group === 'ocr'} />,
    <TranslationSettingsPanel runtime={runtime} locale={locale} active={visible && group === 'services'} />, backup, sync];
  return <Tabs className={visible ? 'settings-layout' : undefined} value={group} onValueChange={changeGroup} orientation="vertical">
    <TabsList hidden={!visible} className="settings-menu" aria-label={text.modules[7]}>{groups.map((value, index) =>
      <TabsTrigger key={value} value={value} disabled={disabled} data-settings-group={value}>{value === 'sync' ? syncMessages[locale].title : text.settingsGroups[index]}</TabsTrigger>)}</TabsList>
    <div>{groups.map((value, index) => {
      const active = visible && group === value, background = value === 'backup';
      return <TabsContent key={value} value={value} forceMount role={background && !active ? undefined : 'tabpanel'}
        tabIndex={active ? 0 : -1} hidden={!background && !active} className="settings-pane lx-enter">
        {background ? backup : visible && (active || visited.includes(value)) && <fieldset className="backup-controls" disabled={disabled}>{panels[index]}</fieldset>}
      </TabsContent>;
    })}</div>
  </Tabs>;
}
