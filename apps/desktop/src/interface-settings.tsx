import type { Locale, Messages, Theme } from './content';
import type { useInterfacePreferences } from './use-interface-preferences';

const themes: readonly Theme[] = ['neo_ink', 'e_ink', 'gray_eink'];
const locales: readonly Locale[] = ['zh', 'en', 'fr'];
const localeNames = ['中文', 'English', 'Français'] as const;

export function InterfaceSettings({ text, preferences }: { readonly text: Messages; readonly preferences: ReturnType<typeof useInterfacePreferences> }) {
  return <section className="interface-settings" aria-labelledby="interface-heading">
    <h3 id="interface-heading">{text.settingsGroups[0]}</h3>
    <fieldset className="interface-choices" disabled={preferences.disabled} aria-describedby="interface-preferences-state">
      <legend>{text.language}</legend><div className="preference-cards">{locales.map((value, index) =>
        <label key={value}><input type="radio" name="interface-locale" value={value} checked={preferences.value.locale === value}
          onChange={() => { void preferences.choose({ ...preferences.value, locale: value }); }} /><span>{localeNames[index]}</span></label>)}</div>
    </fieldset>
    <fieldset className="interface-choices" disabled={preferences.disabled} aria-describedby="interface-preferences-state">
      <legend>{text.theme}</legend><div className="preference-cards theme-cards">{themes.map((value, index) =>
        <label key={value}><input type="radio" name="interface-theme" value={value} checked={preferences.value.theme === value}
          onChange={() => { void preferences.choose({ ...preferences.value, theme: value }); }} /><span className="theme-sample" data-sample={value} aria-hidden="true" /><span>{text.themes[index]}</span></label>)}</div>
    </fieldset>
  </section>;
}
