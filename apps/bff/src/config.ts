export interface BffEnvironment {
  readonly PUBLIC_ORIGIN: string;
  readonly GOOGLE_CLIENT_ID?: string;
  readonly GOOGLE_CLIENT_SECRET?: string;
  readonly ALLOWED_GOOGLE_SUBS?: string;
  readonly ALLOWED_GOOGLE_EMAILS?: string;
  readonly MICROSOFT_CLIENT_ID?: string;
  readonly MICROSOFT_CLIENT_SECRET?: string;
  readonly ALLOWED_MICROSOFT_SUBS?: string;
  readonly ALLOWED_MICROSOFT_EMAILS?: string;
  readonly COOKIE_SEALING_KEY: string;
  readonly COOKIE_SEALING_KID?: string;
  readonly PREVIOUS_COOKIE_SEALING_KEYS?: string;
  readonly SESSION_TTL_SECONDS?: string;
  readonly EXTRA_CONNECT_SRC?: string;
}

export class BffError extends Error {
  readonly status: number;
  constructor(code: string, status: number) {
    super(code);
    this.status = status;
  }
}

export interface BffConfig {
  readonly origin: string;
  readonly clientId: string;
  readonly clientSecret: string;
  readonly allowedSubs: ReadonlySet<string>;
  readonly allowedEmails: ReadonlySet<string>;
  readonly sessionTtl: number;
  readonly connectSources: readonly string[];
  readonly microsoft: ProviderConfig;
}

export type Provider = 'google_drive' | 'onedrive';
export type ProviderConfig = Pick<BffConfig, 'clientId' | 'clientSecret' | 'allowedSubs' | 'allowedEmails'>;

function list(value = ''): readonly string[] {
  return value.split(/[\s,]+/u).filter(Boolean);
}

function connectSources(value = ''): readonly string[] {
  return list(value).map((source) => {
    const url = new URL(source);
    if (url.protocol !== 'https:' || url.origin !== source || url.username || url.password ||
        !/^[a-z\d.-]+$/iu.test(url.hostname)) {
      throw new BffError('invalid_extra_connect_src', 503);
    }
    return url.origin;
  });
}

function publicOrigin(value: string): string {
  const url = new URL(value);
  if (url.protocol !== 'https:' || url.origin !== value || url.username || url.password) {
    throw new BffError('invalid_public_origin', 503);
  }
  return url.origin;
}

function sessionLifetime(value = '2592000'): number {
  const ttl = Number(value);
  if (!Number.isSafeInteger(ttl) || ttl < 600 || ttl > 7_776_000) {
    throw new BffError('invalid_session_ttl', 503);
  }
  return ttl;
}

export function configure(env: BffEnvironment): BffConfig {
  return {
    origin: publicOrigin(env.PUBLIC_ORIGIN), clientId: env.GOOGLE_CLIENT_ID?.trim() ?? '',
    clientSecret: env.GOOGLE_CLIENT_SECRET ?? '', sessionTtl: sessionLifetime(env.SESSION_TTL_SECONDS),
    allowedSubs: new Set(list(env.ALLOWED_GOOGLE_SUBS)),
    allowedEmails: new Set(list(env.ALLOWED_GOOGLE_EMAILS).map((email) => email.toLowerCase())),
    connectSources: connectSources(env.EXTRA_CONNECT_SRC),
    microsoft: { clientId: env.MICROSOFT_CLIENT_ID?.trim() ?? '', clientSecret: env.MICROSOFT_CLIENT_SECRET ?? '',
      allowedSubs: new Set(list(env.ALLOWED_MICROSOFT_SUBS)),
      allowedEmails: new Set(list(env.ALLOWED_MICROSOFT_EMAILS).map((email) => email.toLowerCase())) },
  };
}

export function requireAdmission(config: BffConfig): void {
  if (!config.clientId || !config.clientSecret) throw new BffError('provider_not_configured', 503);
  if (!config.allowedSubs.size && !config.allowedEmails.size) throw new BffError('allowlist_not_configured', 503);
}

export interface Identity {
  readonly sub: string;
  readonly email?: string;
  readonly email_verified: boolean;
  readonly tenant_id?: string;
}

export function admitted(config: BffConfig, identity: Identity): boolean {
  return config.allowedSubs.has(identity.sub) ||
    (identity.email_verified && !!identity.email && config.allowedEmails.has(identity.email.toLowerCase()));
}
