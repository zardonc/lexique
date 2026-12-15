import { Button } from './components/ui/button';
import { Input } from './components/ui/input';
import type { Locale } from './content';
import {
  tencentActionLabels, tencentLanguages, tencentRegions, tencentSettingsMessages,
} from './ocr-content';
import type {
  TencentCloudOcrAction, TencentCloudOcrPreferences, TencentCredentialState,
} from './platform/ocr';

export interface TencentDraftCredentials {
  readonly secretId: string;
  readonly secretKey: string;
}

interface TencentFieldsetProps {
  readonly value: TencentCloudOcrPreferences;
  readonly locale: Locale;
  readonly disabled: boolean;
  readonly credentialState: TencentCredentialState;
  readonly draft: TencentDraftCredentials;
  readonly statusMessage: string;
  readonly onChange: (next: TencentCloudOcrPreferences) => void;
  readonly onDraftChange: (next: TencentDraftCredentials) => void;
  readonly onClearCredentials: () => void;
  readonly onTestConnection: () => void;
}

const tencentActions: readonly TencentCloudOcrAction[] = ['general_basic', 'general_accurate'];

export function TencentCloudFieldset({
  value, locale, disabled, credentialState, draft, statusMessage,
  onChange, onDraftChange, onClearCredentials, onTestConnection,
}: TencentFieldsetProps) {
  const text = tencentSettingsMessages[locale];
  const actionLabels = tencentActionLabels[locale];
  const regions = tencentRegions[locale];
  const languages = tencentLanguages[locale];

  return <fieldset className="ocr-tencent-settings">
    <legend>{text.title}</legend>
    <p className="ocr-privacy-notice" role="note">{text.privacyNotice}</p>
    <label>{text.action}<select value={value.action} disabled={disabled}
      onChange={(event) => onChange({ ...value, action: event.target.value as TencentCloudOcrAction })}>
      {tencentActions.map((action) => <option key={action} value={action}>{actionLabels[action]}</option>)}
    </select></label>
    <label>{text.region}<select value={value.region} disabled={disabled}
      onChange={(event) => onChange({ ...value, region: event.target.value })}>
      {regions.map(([code, label]) => <option key={code} value={code}>{label}</option>)}
    </select></label>
    <label>{text.language}<select value={value.language} disabled={disabled}
      onChange={(event) => onChange({ ...value, language: event.target.value })}>
      {languages.map(([code, label]) => <option key={code} value={code}>{label}</option>)}
    </select></label>
    <label>{text.timeout}<Input type="number" min={1} max={120} value={value.timeout_seconds} disabled={disabled}
      onChange={(event) => {
        const parsed = Number.parseInt(event.target.value, 10);
        if (!Number.isNaN(parsed)) onChange({ ...value, timeout_seconds: Math.max(1, Math.min(120, parsed)) });
      }} /></label>
    <label>{text.secretId}<Input type="password" value={draft.secretId} autoComplete="off" disabled={disabled}
      onChange={(event) => onDraftChange({ ...draft, secretId: event.target.value })} /></label>
    <label>{text.secretKey}<Input type="password" value={draft.secretKey} autoComplete="off" disabled={disabled}
      onChange={(event) => onDraftChange({ ...draft, secretKey: event.target.value })} /></label>
    <p>{text.credState}: {text[credentialState]}</p>
    <div className="actions">
      <Button variant="outline" disabled={disabled} onClick={onClearCredentials}>{text.clearCreds}</Button>
      <Button variant="outline" disabled={disabled} onClick={onTestConnection}>{text.testConnection}</Button>
    </div>
    {statusMessage && <p role="status">{statusMessage}</p>}
  </fieldset>;
}
