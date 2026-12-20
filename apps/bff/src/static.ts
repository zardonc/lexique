import { readFile, stat } from 'node:fs/promises';
import { extname, isAbsolute, relative, resolve } from 'node:path';

const mimeTypes: Readonly<Record<string, string>> = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8',
  '.json': 'application/json', '.wasm': 'application/wasm', '.svg': 'image/svg+xml',
  '.png': 'image/png', '.ico': 'image/x-icon', '.woff2': 'font/woff2',
  '.webmanifest': 'application/manifest+json', '.txt': 'text/plain; charset=utf-8',
};

function filePath(root: string, pathname: string): string | undefined {
  const decoded = decodeURIComponent(pathname);
  if (decoded.split(/[\\/]/u).some((part) => part.startsWith('.'))) return undefined;
  const target = resolve(root, `.${decoded}`);
  const offset = relative(root, target);
  if (offset.startsWith('..') || isAbsolute(offset)) return undefined;
  return target;
}

async function findAsset(root: string, request: Request): Promise<string | undefined> {
  const url = new URL(request.url);
  const target = filePath(root, url.pathname);
  if (!target) return undefined;
  try {
    const info = await stat(target);
    return info.isDirectory() ? resolve(target, 'index.html') : target;
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code !== 'ENOENT') throw error;
    if (!extname(url.pathname) && request.headers.get('accept')?.includes('text/html')) return resolve(root, 'index.html');
    return undefined;
  }
}

export function staticAssets(directory: string) {
  const root = resolve(directory);
  return async (request: Request): Promise<Response> => {
    const target = await findAsset(root, request);
    if (!target) return new Response(null, { status: 404 });
    try {
      const content = await readFile(target);
      return new Response(request.method === 'HEAD' ? null : content, { headers: {
        'content-type': mimeTypes[extname(target)] ?? 'application/octet-stream',
        'content-length': String(content.length), 'cache-control': 'no-cache',
      } });
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code === 'ENOENT') return new Response(null, { status: 404 });
      throw error;
    }
  };
}
