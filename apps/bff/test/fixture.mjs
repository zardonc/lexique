import { createServer } from 'node:http';
import { once } from 'node:events';
import { createHash } from 'node:crypto';
import { createBff } from '../src/handler.ts';

export const publicOrigin = 'https://lexique.example';
export const environment = {
  PUBLIC_ORIGIN: publicOrigin,
  GOOGLE_CLIENT_ID: 'fixture-client.apps.googleusercontent.com',
  GOOGLE_CLIENT_SECRET: 'synthetic-secret',
  COOKIE_SEALING_KEY: Buffer.alloc(32, 1).toString('base64url'),
  COOKIE_SEALING_KID: 'first',
  ALLOWED_GOOGLE_SUBS: 'learner-1',
};

export async function listen(server) {
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  return {
    url: `http://127.0.0.1:${server.address().port}`,
    close: () => new Promise((resolve, reject) => {
      server.closeAllConnections();
      server.close((error) => error ? reject(error) : resolve());
    }),
  };
}

export async function serve(handler) {
  return listen(createServer(async (req, res) => {
    const response = await handler(new Request(`${publicOrigin}${req.url}`, {
      method: req.method, headers: req.headers,
    }), { ip: req.socket.remoteAddress });
    const headers = Object.fromEntries(response.headers);
    headers['set-cookie'] = response.headers.getSetCookie();
    res.writeHead(response.status, headers);
    res.end(Buffer.from(await response.arrayBuffer()));
  }));
}

export class CookieJar {
  values = new Map();
  apply(response) {
    for (const cookie of response.headers.getSetCookie()) {
      const [pair] = cookie.split(';');
      const separator = pair.indexOf('=');
      const name = pair.slice(0, separator);
      const value = pair.slice(separator + 1);
      if (value) this.values.set(name, value);
      else this.values.delete(name);
    }
  }
  header() { return [...this.values].map(([key, value]) => `${key}=${value}`).join('; '); }
  renewal() { return [...this.values].findLast(([name]) => name.startsWith('__Host-lexique_refresh-'))?.[1]; }
}

async function signJwt(key, claims, fault) {
  const header = Buffer.from(JSON.stringify({ alg: 'RS256', kid: 'fixture' })).toString('base64url');
  const payload = Buffer.from(JSON.stringify(claims)).toString('base64url');
  const input = `${header}.${payload}`;
  const signature = await crypto.subtle.sign('RSASSA-PKCS1-v1_5', key, new TextEncoder().encode(input));
  const bytes = new Uint8Array(signature);
  if (fault === 'signature') bytes[0] ^= 1;
  return `${input}.${Buffer.from(bytes).toString('base64url')}`;
}

async function readForm(req) {
  const chunks = [];
  for await (const chunk of req) chunks.push(chunk);
  return new URLSearchParams(Buffer.concat(chunks).toString());
}

function authorize(url, codes) {
  const params = url.searchParams;
  if (params.get('code_challenge_method') !== 'S256' || !params.get('nonce')) return new Response(null, { status: 400 });
  const code = crypto.randomUUID();
  codes.set(code, Object.fromEntries(params));
  const target = new URL(params.get('redirect_uri'));
  target.searchParams.set('code', code);
  target.searchParams.set('state', params.get('state'));
  return new Response(null, { status: 302, headers: { location: target.href } });
}

async function grant(req, state) {
  const params = await readForm(req);
  if (params.get('client_secret') !== state.clientSecret) return Response.json({ error: 'invalid_client' }, { status: 401 });
  if (params.get('grant_type') === 'refresh_token') return refresh(params, state);
  const authorization = state.codes.get(params.get('code'));
  state.codes.delete(params.get('code'));
  const challenge = createHash('sha256').update(params.get('code_verifier') ?? '').digest('base64url');
  if (!authorization || challenge !== authorization.code_challenge || params.get('redirect_uri') !== authorization.redirect_uri) {
    return Response.json({ error: 'invalid_grant' }, { status: 400 });
  }
  const now = Math.floor(Date.now() / 1000);
  const claims = { iss: state.tokenIssuer ?? state.issuer, aud: state.clientId, sub: 'learner-1',
    iat: now, exp: now + 3600, nonce: authorization.nonce, email: 'learner@example.com', email_verified: true, ...state.claims };
  const refresh_token = state.omitRefresh ? undefined : `refresh-${crypto.randomUUID()}${state.largeRefresh ? 'x'.repeat(4000) : ''}`;
  if (refresh_token) state.refreshTokens.add(refresh_token);
  return Response.json({ access_token: 'short-lived-fixture', token_type: 'Bearer', expires_in: 3600,
    refresh_token, id_token: await signJwt(state.key, claims, state.fault) });
}

async function refresh(params, state) {
  const token = params.get('refresh_token');
  if (!state.refreshTokens.delete(token) || state.rejectRefresh) {
    await state.afterRefreshFailure?.();
    return Response.json({ error: 'invalid_grant' }, { status: 400 });
  }
  const next = `refresh-${crypto.randomUUID()}${state.largeRefresh ? 'x'.repeat(4000) : ''}`;
  state.refreshTokens.add(next);
  const now = Math.floor(Date.now() / 1000);
  const idToken = state.refreshClaims ? await signJwt(state.key, { iss: state.tokenIssuer ?? state.issuer, aud: state.clientId,
    sub: 'learner-1', exp: now + 3600, iat: now, email: 'learner@example.com', email_verified: true,
    ...state.refreshClaims }, state.fault) : undefined;
  await state.afterRefresh?.();
  return Response.json({ access_token: 'renewed-fixture', token_type: 'Bearer',
    expires_in: state.omitExpiry ? undefined : 3600, refresh_token: next, id_token: idToken });
}

export async function identityProvider() {
  const keys = await crypto.subtle.generateKey({ name: 'RSASSA-PKCS1-v1_5', modulusLength: 2048,
    publicExponent: new Uint8Array([1, 0, 1]), hash: 'SHA-256' }, true, ['sign', 'verify']);
  const jwk = await crypto.subtle.exportKey('jwk', keys.publicKey);
  const state = { codes: new Map(), refreshTokens: new Set(), revoked: [], key: keys.privateKey, claims: {}, fault: null,
    clientId: environment.GOOGLE_CLIENT_ID, clientSecret: environment.GOOGLE_CLIENT_SECRET };
  const server = await listen(createServer(async (req, res) => {
    const url = new URL(req.url, state.issuer);
    if (url.pathname === '/token' && state.truncatedResponse) {
      req.resume();
      res.writeHead(200, { 'content-type': 'application/json', 'content-length': '200' });
      res.end('{"access_token":');
      return;
    }
    const response = await idpResponse({ req, url, state, jwk });
    res.writeHead(response.status, Object.fromEntries(response.headers));
    res.end(await response.text());
  }));
  state.issuer = server.url;
  const metadata = { issuer: server.url, authorization_endpoint: `${server.url}/authorize`,
    token_endpoint: `${server.url}/token`, jwks_uri: `${server.url}/jwks`, revocation_endpoint: `${server.url}/revoke`,
    id_token_signing_alg_values_supported: ['RS256'] };
  return { ...server, metadata, state };
}

async function idpResponse({ req, url, state, jwk }) {
  if (state.unavailable) return Response.json({ error: 'temporarily_unavailable' }, { status: 503 });
  if (url.pathname === '/authorize') return authorize(url, state.codes);
  if (url.pathname === '/jwks') return Response.json({ keys: [{ ...jwk, kid: 'fixture', alg: 'RS256', use: 'sig', ...state.jwkIssuer ? { issuer: state.jwkIssuer } : {} }] });
  if (url.pathname === '/token') return grant(req, state);
  if (url.pathname === '/revoke') {
    const params = await readForm(req);
    state.revoked.push(params.get('token'));
    state.refreshTokens.delete(params.get('token'));
    return new Response(null, { status: 200 });
  }
  return new Response(null, { status: 404 });
}

export async function setup(t, options = {}) {
  const idp = await identityProvider();
  t.after(idp.close);
  const app = await serve(createBff({ ...environment, ...options.env }, {
    google: { ...idp.metadata, ...options.metadata }, insecureLoopback: true, ...options.dependencies,
  }));
  t.after(app.close);
  return { app, idp, jar: new CookieJar() };
}

export async function microsoftSetup(t, options = {}) {
  const idp = await identityProvider(); t.after(idp.close);
  const tenant = '9188040d-6c67-4c5b-b112-36a304b66dad';
  idp.state.clientId = '11111111-2222-4333-8444-555555555555';
  idp.state.tokenIssuer = `https://login.microsoftonline.com/${tenant}/v2.0`;
  idp.state.jwkIssuer = 'https://login.microsoftonline.com/{tenantid}/v2.0';
  idp.state.claims = { tid: tenant, email_verified: undefined, ...options.claims };
  const app = await serve(createBff({ ...environment, MICROSOFT_CLIENT_ID: idp.state.clientId,
    MICROSOFT_CLIENT_SECRET: idp.state.clientSecret, ALLOWED_MICROSOFT_SUBS: `${tenant}:learner-1`, ...options.env }, {
    google: idp.metadata, microsoft: { ...idp.metadata, issuer: 'https://login.microsoftonline.com/{tenantid}/v2.0' },
    insecureLoopback: true, ...options.dependencies,
  })); t.after(app.close);
  return { app, idp, jar: new CookieJar(), provider: 'onedrive', subject: `${tenant}:learner-1` };
}

export async function login(fixture) {
  const response = await fetch(`${fixture.app.url}/api/auth/${fixture.provider ?? 'google_drive'}/login`, {
    redirect: 'manual', headers: { cookie: fixture.jar.header() },
  });
  fixture.jar.apply(response);
  return response;
}

export async function callback(fixture, authorizationResponse) {
  const authorized = await fetch(authorizationResponse.headers.get('location'), { redirect: 'manual' });
  const location = new URL(authorized.headers.get('location'));
  const response = await fetch(`${fixture.app.url}${location.pathname}${location.search}`, {
    redirect: 'manual', headers: { cookie: fixture.jar.header() },
  });
  fixture.jar.apply(response);
  return response;
}

export async function post(fixture, action = 'token', headers = {}) {
  const response = await fetch(`${fixture.app.url}/api/auth/${fixture.provider ?? 'google_drive'}/${action}`, { method: 'POST',
    headers: { cookie: fixture.jar.header(), origin: publicOrigin, 'sec-fetch-site': 'same-origin', 'x-lexique-csrf': '1', ...headers } });
  fixture.jar.apply(response);
  return response;
}

export async function sealedFixtureCookie(name, payload) {
  const encoder = new TextEncoder();
  const master = await crypto.subtle.importKey('raw', Buffer.alloc(32, 1), 'HKDF', false, ['deriveKey']);
  const key = await crypto.subtle.deriveKey({ name: 'HKDF', hash: 'SHA-256', salt: encoder.encode('lexique-bff-v1'),
    info: encoder.encode(name.startsWith('__Host-lexique_oauth-') ? '__Host-lexique_oauth' : name) }, master, { name: 'AES-GCM', length: 256 }, false, ['encrypt']);
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const ciphertext = await crypto.subtle.encrypt({ name: 'AES-GCM', iv, additionalData: encoder.encode(`${name}|v1|first`) },
    key, encoder.encode(JSON.stringify({ ...payload, kid: 'first' })));
  return `v1.first.${Buffer.from(iv).toString('base64url')}.${Buffer.from(ciphertext).toString('base64url')}`;
}
