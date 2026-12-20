import { BffError } from './config.ts';
import type { BffConfig } from './config.ts';

export function checkCsrf(request: Request, origin: string): void {
  if (request.headers.get('origin') !== origin || request.headers.get('sec-fetch-site') !== 'same-origin' ||
      request.headers.get('x-lexique-csrf') !== '1') throw new BffError('csrf_rejected', 403);
}

export function secureResponse(response: Response, config: BffConfig, api: boolean): Response {
  const headers = new Headers(response.headers);
  const connect = ["'self'", 'https://www.googleapis.com', 'https://graph.microsoft.com',
    'https://*.files.1drv.com', 'https://*.1drv.com', 'https://*.sharepoint.com', ...config.connectSources];
  headers.set('content-security-policy', ["default-src 'none'", "script-src 'self' 'wasm-unsafe-eval'",
    `connect-src ${connect.join(' ')}`, "worker-src 'self'", "style-src 'self'", "img-src 'self' data: blob:", "font-src 'self'",
    "frame-ancestors 'none'", "base-uri 'none'", "form-action 'self'", "object-src 'none'"].join('; '));
  headers.set('x-content-type-options', 'nosniff');
  headers.set('referrer-policy', 'no-referrer');
  headers.set('strict-transport-security', 'max-age=31536000');
  headers.set('x-frame-options', 'DENY');
  if (api) { headers.set('cache-control', 'no-store'); headers.set('pragma', 'no-cache'); }
  headers.delete('access-control-allow-origin');
  return new Response(response.body, { status: response.status, headers });
}
