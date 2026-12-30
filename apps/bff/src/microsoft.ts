import * as oauth from 'oauth4webapi';
import { BffError } from './config.ts';
import type { BffConfig, Identity } from './config.ts';
import type { OAuthCookie } from './cookies.ts';
import { boundedFetch, requireLifetime } from './google.ts';

const authority = 'https://login.microsoftonline.com';
export const microsoftMetadata: oauth.AuthorizationServer = {
  issuer: `${authority}/{tenantid}/v2.0`, authorization_endpoint: `${authority}/common/oauth2/v2.0/authorize`,
  token_endpoint: `${authority}/common/oauth2/v2.0/token`, jwks_uri: `${authority}/common/discovery/v2.0/keys`,
  id_token_signing_alg_values_supported: ['RS256'],
};
export interface MicrosoftDependencies {
  readonly microsoft?: oauth.AuthorizationServer;
  readonly insecureLoopback?: boolean;
  readonly fetch?: typeof fetch;
}

function processingServer(as: oauth.AuthorizationServer, tokens: oauth.TokenEndpointResponse): oauth.AuthorizationServer {
  if (!tokens.id_token) return as;
  const payload = tokens.id_token.split('.')[1];
  const bytes = Uint8Array.from(atob(payload.replaceAll('-', '+').replaceAll('_', '/')), (char) => char.charCodeAt(0));
  const claims = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes));
  if (typeof claims.tid !== 'string' || !/^[a-f\d]{8}-(?:[a-f\d]{4}-){3}[a-f\d]{12}$/iu.test(claims.tid)) {
    throw new BffError('invalid_identity_token', 403);
  }
  const issuer = as.issuer.replace('{tenantid}', claims.tid);
  if (claims.iss !== issuer) throw new BffError('invalid_identity_token', 403);
  // Unverified tid only selects a fixed-authority tenant. The processor and signature validator admit the claims.
  const jwks_uri = as.jwks_uri === microsoftMetadata.jwks_uri ? `${authority}/${claims.tid}/discovery/v2.0/keys` : as.jwks_uri;
  return { ...as, issuer, jwks_uri };
}
function identity(tokens: oauth.TokenEndpointResponse): Identity {
  const claims = oauth.getValidatedIdTokenClaims(tokens);
  if (!claims?.sub || typeof claims.tid !== 'string') throw new BffError('invalid_identity_token', 403);
  return { sub: `${claims.tid}:${claims.sub}`, tenant_id: claims.tid, email: typeof claims.email === 'string' ? claims.email : undefined,
    email_verified: claims.email_verified === true };
}
function requestOptions(as: oauth.AuthorizationServer, dependencies: MicrosoftDependencies): oauth.TokenEndpointRequestOptions & oauth.ValidateSignatureOptions {
  const result: oauth.TokenEndpointRequestOptions & oauth.ValidateSignatureOptions = {
    [oauth.customFetch]: (input, init) => boundedFetch(input, init, dependencies.fetch ?? fetch),
  };
  if (dependencies.insecureLoopback && dependencies.microsoft) {
    if ([as.authorization_endpoint, as.token_endpoint, as.jwks_uri].some((url) => !url || new URL(url).hostname !== '127.0.0.1')) {
      throw new BffError('invalid_loopback_fixture', 503);
    }
    result[oauth.allowInsecureRequests] = true;
  }
  return result;
}
function signatureOptions(server: oauth.AuthorizationServer, dependencies: MicrosoftDependencies): oauth.ValidateSignatureOptions {
  return { ...requestOptions(server, dependencies), [oauth.customFetch]: async (url, init) => {
    const response = await boundedFetch(url, init, dependencies.fetch ?? fetch);
    if (!response.ok) return response;
    const value = await response.json() as { keys?: unknown }, tenant = server.issuer.split('/').at(-2)!;
    if (!Array.isArray(value.keys)) throw new BffError('invalid_provider_response', 502);
    const keys = value.keys.filter((key) => key && typeof key.issuer === 'string' && key.issuer.replace('{tenantid}', tenant) === server.issuer);
    return Response.json({ keys });
  } };
}
export function createMicrosoft(config: BffConfig, dependencies: MicrosoftDependencies) {
  const as = dependencies.microsoft ?? microsoftMetadata, options = requestOptions(as, dependencies);
  const client: oauth.Client = { client_id: config.clientId, id_token_signed_response_alg: 'RS256', [oauth.clockTolerance]: 0 };
  const authentication = () => oauth.ClientSecretPost(config.clientSecret);
  const redirectUri = `${config.origin}/api/auth/onedrive/callback`;
  async function authorize(temporary: OAuthCookie) {
    const url = new URL(as.authorization_endpoint!);
    url.search = new URLSearchParams({ client_id: client.client_id, redirect_uri: redirectUri, response_type: 'code',
      scope: 'openid profile email offline_access https://graph.microsoft.com/Files.ReadWrite.AppFolder',
      state: temporary.state, nonce: temporary.nonce, code_challenge_method: 'S256',
      code_challenge: await oauth.calculatePKCECodeChallenge(temporary.code_verifier) }).toString();
    if (temporary.consent_retry) url.searchParams.set('prompt', 'consent');
    return url.href;
  }
  async function exchange(url: URL, temporary: OAuthCookie) {
    try {
      const params = oauth.validateAuthResponse(as, client, url, temporary.state);
      const response = await oauth.authorizationCodeGrantRequest(as, client, authentication(), params, redirectUri, temporary.code_verifier, options);
      const server = processingServer(as, await response.clone().json());
      const tokens = await oauth.processAuthorizationCodeResponse(server, client, response, { expectedNonce: temporary.nonce, requireIdToken: true });
      await oauth.validateApplicationLevelSignature(server, response, signatureOptions(server, dependencies)); requireLifetime(tokens);
      return { tokens, identity: identity(tokens) };
    } catch (cause) {
      if (cause instanceof BffError && cause.message === 'provider_unavailable') throw cause;
      throw new BffError('invalid_identity_or_authorization', 403);
    }
  }
  async function refresh(token: string) {
    try {
      const response = await oauth.refreshTokenGrantRequest(as, client, authentication(), token, options);
      const server = processingServer(as, await response.clone().json());
      const tokens = await oauth.processRefreshTokenResponse(server, client, response);
      if (tokens.id_token) await oauth.validateApplicationLevelSignature(server, response, signatureOptions(server, dependencies));
      requireLifetime(tokens); return { tokens, identity: tokens.id_token ? identity(tokens) : undefined };
    } catch (cause) {
      if (cause instanceof BffError) throw cause;
      throw new BffError('refresh_failed', 401);
    }
  }
  // Microsoft has no per-token revocation endpoint. Logout clears the sealed local session.
  async function revoke(token?: string): Promise<void> { void token; }
  return { authorize, exchange, refresh, revoke };
}
