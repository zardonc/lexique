import { createServer } from 'node:http';
import type { IncomingMessage, ServerResponse } from 'node:http';
import { once } from 'node:events';
import { createBff } from './handler.ts';
import type { BffDependencies, BffEnvironment } from './handler.ts';
import { staticAssets } from './static.ts';

interface NodeOptions {
  readonly staticDirectory: string;
  readonly dependencies?: BffDependencies;
}

function webRequest(req: IncomingMessage, origin: string): Request {
  if (!req.url?.startsWith('/') || req.url.startsWith('//')) throw new Error('invalid_request_target');
  const url = new URL(req.url, origin);
  const headers = new Headers();
  for (let index = 0; index < req.rawHeaders.length; index += 2) {
    headers.append(req.rawHeaders[index], req.rawHeaders[index + 1]);
  }
  return new Request(url, { method: req.method, headers });
}

async function writeResponse(response: Response, res: ServerResponse): Promise<void> {
  for (const [name, value] of response.headers) if (name !== 'set-cookie') res.setHeader(name, value);
  res.setHeader('set-cookie', response.headers.getSetCookie());
  res.statusCode = response.status;
  if (!response.body) { res.end(); return; }
  const reader = response.body.getReader();
  try {
    for (;;) {
      const part = await reader.read();
      if (part.done || res.destroyed) break;
      if (!res.write(part.value)) await once(res, 'drain');
    }
  } finally { await reader.cancel(); }
  res.end();
}

export function createNodeServer(env: BffEnvironment, options: NodeOptions) {
  const handler = createBff(env, { ...options.dependencies, assets: staticAssets(options.staticDirectory) });
  return createServer({ requestTimeout: 30_000, headersTimeout: 15_000, maxHeaderSize: 16_384 }, (req, res) => {
    req.resume();
    void (async () => {
      try {
        const request = webRequest(req, env.PUBLIC_ORIGIN);
        const response = await handler(request, { ip: req.socket.remoteAddress });
        await writeResponse(response, res);
      } catch {
        if (!res.headersSent) res.writeHead(503, { 'content-type': 'application/json', 'cache-control': 'no-store' });
        res.end('{"error":"service_unavailable"}');
      }
    })();
  });
}
