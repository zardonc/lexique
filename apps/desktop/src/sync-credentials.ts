import {
  googleClientIdMaxLength,
  googleClientIdPattern,
  googleClientSecretMaxLength,
  googleClientSecretPattern,
} from './platform/sync';
import type { SyncView } from './platform/sync';
import { onedriveClientIdPattern } from './platform/sync';

export interface CredentialDraft {
  readonly clientId: string;
  readonly clientSecret: string;
}

export type CredentialErrorKey =
  | 'missing_client_id'
  | 'missing_client_secret'
  | 'invalid_client_id'
  | 'invalid_client_secret';

export type LoginResolution =
  | { readonly kind: 'builtin_default' }
  | { readonly kind: 'saved_custom' }
  | { readonly kind: 'custom_draft'; readonly clientId: string; readonly clientSecret: string }
  | { readonly kind: 'invalid_draft'; readonly error: CredentialErrorKey }
  | { readonly kind: 'configuration_required' };

const clientIdRegex = new RegExp(`^${googleClientIdPattern}$`);
const clientSecretRegex = new RegExp(`^${googleClientSecretPattern}$`);

type CredentialValidation = { readonly ok: true; readonly draft: CredentialDraft } | { readonly ok: false; readonly error: CredentialErrorKey };

function validateOneDriveDraft(clean: CredentialDraft): CredentialValidation {
  if (clean.clientSecret) return { ok: false, error: 'invalid_client_secret' };
  if (!new RegExp(`^${onedriveClientIdPattern}$`).test(clean.clientId) || clean.clientId === '00000000-0000-0000-0000-000000000000') return { ok: false, error: 'invalid_client_id' };
  return { ok: true, draft: { clientId: clean.clientId, clientSecret: '' } };
}

export function normalizeDraft(draft: CredentialDraft): CredentialDraft {
  return { clientId: draft.clientId.trim(), clientSecret: draft.clientSecret.trim() };
}

export function hasAnyDraft(draft: CredentialDraft): boolean {
  const clean = normalizeDraft(draft);
  return clean.clientId.length > 0 || clean.clientSecret.length > 0;
}

export function validateCredentialDraft(
  draft: CredentialDraft,
  provider: SyncView['provider'] = 'google_drive',
): CredentialValidation {
  const clean = normalizeDraft(draft);
  if (!clean.clientId) return { ok: false, error: 'missing_client_id' };
  if (provider === 'onedrive') return validateOneDriveDraft(clean);
  if (!clean.clientSecret) return { ok: false, error: 'missing_client_secret' };
  if (clean.clientId.length > googleClientIdMaxLength || !clientIdRegex.test(clean.clientId)) {
    return { ok: false, error: 'invalid_client_id' };
  }
  if (clean.clientSecret.length > googleClientSecretMaxLength || !clientSecretRegex.test(clean.clientSecret)) {
    return { ok: false, error: 'invalid_client_secret' };
  }
  return { ok: true, draft: clean };
}

export function resolveLoginMode(view: SyncView, draft: CredentialDraft): LoginResolution {
  if (hasAnyDraft(draft)) {
    const checked = validateCredentialDraft(draft, view.provider);
    if (!checked.ok) return { kind: 'invalid_draft', error: checked.error };
    return { kind: 'custom_draft', clientId: checked.draft.clientId, clientSecret: checked.draft.clientSecret };
  }
  if (view.client_mode === 'byo') return { kind: 'saved_custom' };
  if (view.default_client_available) return { kind: 'builtin_default' };
  return { kind: 'configuration_required' };
}

export function isSyncConnected(view: SyncView | null | undefined): boolean {
  return !!(view?.folder_id || view?.account_email);
}
