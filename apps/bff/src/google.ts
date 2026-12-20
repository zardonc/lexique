import * as oauth from 'oauth4webapi';
import { BffError } from './config.ts';
import type { BffConfig, Identity } from './config.ts';
import type { OAuthCookie } from './cookies.ts';

export const googleMetadata: oauth.AuthorizationServer = {
  issuer: 'https://accounts.google.com',
  authorization_endpoint: 'https://accounts.google.com/o/oauth2/v2/auth',
  token_endpoint: 'https://oauth2.googleapis.com/token',
  jwks_uri: 'https://www.googleapis.com/oauth2/v3/certs',
  revocation_endpoint: 'https://oauth2.googleapis.com/revoke',
  id_token_signing_alg_values_supported: ['RS256'],
};

export interface GoogleDependencies {
  readonly google?: oauth.AuthorizationServer;
  readonly insecureLoopback?: boolean;
  readonly fetch?: typeof fetch;
}

export async function boundedFetch(input: Parameters<typeof fetch>[0], init: Parameters<typeof fetch>[1], network: typeof fetch) {
  let response: Response;
  try { response = await network(input, { ...init, redirect: 'manual', signal: AbortSignal.timeout(15_000) }); }
  catch { throw new BffError('provider_unavailable', 503); }
  if (response.status >= 500 || response.status === 429) {
    await response.body?.cancel();
    throw new BffError('provider_unavailable', 503);
  }
  if (!response.body) return response;
  return new Response(await responseBody(response.body), { status: response.status, headers: response.headers });
}

async function responseBody(body: ReadableStream<Uint8Array>): Promise<Blob> {
  const reader = body.getReader();
  const chunks: Uint8Array[] = [];
  let size = 0;
  try {
    for (;;) {
      const part = await reader.read();
      if (part.done) break;
      size += part.value.length;
      if (size > 262_144) throw new BffError('invalid_provider_response', 502);
      chunks.push(part.value);
    }
  } catch (error) {
    if (error instanceof BffError) throw error;
    throw new BffError('provider_unavailable', 503);
  } finally { await reader.cancel().catch(() => undefined); }
  return new Blob(chunks.map((chunk) => new Uint8Array(chunk)));
}

function options(dependencies: GoogleDependencies): oauth.TokenEndpointRequestOptions & oauth.ValidateSignatureOptions {
  const result: oauth.TokenEndpointRequestOptions & oauth.ValidateSignatureOptions = {
    [oauth.customFetch]: (input, init) => boundedFetch(input, init, dependencies.fetch ?? fetch),
  };
  if (dependencies.insecureLoopback) {
    const metadata = dependencies.google ?? googleMetadata;
    const endpoints = [metadata.authorization_endpoint, metadata.token_endpoint, metadata.jwks_uri, metadata.revocation_endpoint]
      .filter((value): value is string => typeof value === 'string');
    if (endpoints.some((endpoint) => new URL(endpoint).hostname !== '127.0.0.1')) throw new BffError('invalid_loopback_fixture', 503);
    result[oauth.allowInsecureRequests] = true;
  }
  return result;
}

function identity(result: oauth.TokenEndpointResponse): Identity {
  const claims = oauth.getValidatedIdTokenClaims(result);
  if (!claims?.sub) throw new BffError('invalid_identity_token', 403);
  return { sub: claims.sub, email: typeof claims.email === 'string' ? claims.email : undefined,
    email_verified: claims.email_verified === true };
}

export function requireLifetime(tokens: oauth.TokenEndpointResponse): void {
  if (!Number.isSafeInteger(tokens.expires_in) || !tokens.expires_in || tokens.expires_in < 1) {
    throw new BffError('invalid_provider_response', 502);
  }
}

async function authorizationUrl(as: oauth.AuthorizationServer, client: { clientId: string; redirectUri: string }, temporary: OAuthCookie): Promise<string> {
  const url = new URL(as.authorization_endpoint!);
  url.search = new URLSearchParams({ client_id: client.clientId, redirect_uri: client.redirectUri,
    response_type: 'code', scope: 'openid email https://www.googleapis.com/auth/drive.file',
    state: temporary.state, nonce: temporary.nonce, access_type: 'offline',
    code_challenge_method: 'S256', code_challenge: await oauth.calculatePKCECodeChallenge(temporary.code_verifier) }).toString();
  if (temporary.consent_retry) url.searchParams.set('prompt', 'consent');
  return url.href;
}

function processingServer(as: oauth.AuthorizationServer, tokens: oauth.TokenEndpointResponse): oauth.AuthorizationServer {
  if (as.issuer !== googleMetadata.issuer || !tokens.id_token) return as;
  try {
    const payload = tokens.id_token.split('.')[1].replaceAll('-', '+').replaceAll('_', '/');
    const bytes = Uint8Array.from(atob(payload), (char) => char.charCodeAt(0));
    const claims = JSON.parse(new TextDecoder().decode(bytes));
    // Google documents both issuer spellings. Signature and all claims are still validated below.
    if (claims.iss === 'accounts.google.com') return { ...as, issuer: 'accounts.google.com' };
  } catch { /* The protocol processor rejects malformed ID tokens. */ }
  return as;
}

async function processCode(as: oauth.AuthorizationServer, client: oauth.Client, input: {
  response: Response; tokens: oauth.TokenEndpointResponse; temporary: OAuthCookie; options: oauth.ValidateSignatureOptions;
}) {
  const server = processingServer(as, input.tokens);
  const result = await oauth.processAuthorizationCodeResponse(server, client, input.response,
    { expectedNonce: input.temporary.nonce, requireIdToken: true });
  await oauth.validateApplicationLevelSignature(server, input.response, input.options);
  requireLifetime(result);
  return { tokens: result, identity: identity(result) };
}

async function processRefresh(as: oauth.AuthorizationServer, client: oauth.Client, input: {
  response: Response; tokens: oauth.TokenEndpointResponse; options: oauth.ValidateSignatureOptions;
}) {
  const server = processingServer(as, input.tokens);
  const result = await oauth.processRefreshTokenResponse(server, client, input.response);
  if (result.id_token) await oauth.validateApplicationLevelSignature(server, input.response, input.options);
  requireLifetime(result);
  return { tokens: result, identity: result.id_token ? identity(result) : undefined };
}

export function createGoogle(config: BffConfig, dependencies: GoogleDependencies) {
  const as = dependencies.google ?? googleMetadata;
  const client: oauth.Client = { client_id: config.clientId, id_token_signed_response_alg: 'RS256', [oauth.clockTolerance]: 0 };
  const authentication = () => oauth.ClientSecretPost(config.clientSecret);
  const requestOptions = options(dependencies);
  const redirectUri = `${config.origin}/api/auth/google_drive/callback`;

  async function revoke(token?: string): Promise<void> {
    if (!token) return;
    try { await oauth.revocationRequest(as, client, authentication(), token, requestOptions); }
    catch { /* Local logout and access denial still complete if the provider is unavailable. */ }
  }

  async function authorize(temporary: OAuthCookie): Promise<string> {
    return authorizationUrl(as, { clientId: client.client_id, redirectUri }, temporary);
  }

  async function exchange(url: URL, temporary: OAuthCookie) {
    let tokens: oauth.TokenEndpointResponse | undefined;
    try {
      const params = oauth.validateAuthResponse(as, client, url, temporary.state);
      const response = await oauth.authorizationCodeGrantRequest(as, client, authentication(), params, redirectUri, temporary.code_verifier, requestOptions);
      const raw = await response.clone().json();
      tokens = raw;
      return await processCode(as, client, { response, tokens: raw, temporary, options: requestOptions });
    } catch (error) {
      if (error instanceof BffError && error.message === 'provider_unavailable') throw error;
      await revoke(tokens?.refresh_token ?? tokens?.access_token);
      throw new BffError('invalid_identity_or_authorization', 403);
    }
  }

  async function refresh(token: string) {
    let issued: oauth.TokenEndpointResponse | undefined;
    try {
      const response = await oauth.refreshTokenGrantRequest(as, client, authentication(), token, requestOptions);
      issued = await response.clone().json();
      return await processRefresh(as, client, { response, tokens: issued!, options: requestOptions });
    } catch (error) {
      if (error instanceof BffError && error.message === 'provider_unavailable') throw error;
      await revoke(issued?.refresh_token ?? token);
      if (error instanceof BffError) throw error;
      throw new BffError('refresh_failed', 401);
    }
  }
  return { authorize, exchange, refresh, revoke };
}
