import type { ReactNode } from 'react';
import { Tabs, TabsContent, TabsList, TabsTrigger } from './components/ui/tabs';

interface SettingsTab {
  readonly value: string;
  readonly label: string;
  readonly content: ReactNode;
}

export function SettingsTabs({ label, value, onValueChange, tabs, disabled = false }: {
  readonly label: string; readonly value: string; readonly onValueChange: (value: string) => void;
  readonly tabs: readonly SettingsTab[]; readonly disabled?: boolean;
}) {
  return <Tabs value={value} onValueChange={onValueChange} className="settings-subtabs">
    <TabsList className="settings-tab-strip" aria-label={label}>{tabs.map((tab) =>
      <TabsTrigger key={tab.value} value={tab.value} disabled={disabled}>{tab.label}</TabsTrigger>)}</TabsList>
    {tabs.map((tab) => <TabsContent key={tab.value} value={tab.value} forceMount hidden={value !== tab.value}
      tabIndex={value === tab.value ? 0 : -1} className="settings-tab-panel">{tab.content}</TabsContent>)}
  </Tabs>;
}
