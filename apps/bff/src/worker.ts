import { createBff } from './handler.ts';
import type { BffDependencies, BffEnvironment } from './handler.ts';
import type { RatePolicy } from './rate-limit.ts';

interface RateBinding {
  limit(options: { readonly key: string }): Promise<{ readonly success: boolean }>;
}

export interface WorkerEnvironment extends BffEnvironment {
  readonly ASSETS: { fetch(request: Request): Promise<Response> };
  readonly AUTH_LIMIT: RateBinding;
  readonly TOKEN_LIMIT: RateBinding;
}

export function createWorker(dependencies: BffDependencies = {}) {
  const handlers = new WeakMap<WorkerEnvironment, ReturnType<typeof createBff>>();
  return {
    async fetch(request: Request, env: WorkerEnvironment): Promise<Response> {
      try {
        if (!env.ASSETS || !env.AUTH_LIMIT || !env.TOKEN_LIMIT) throw new Error('missing_bindings');
        let handler = handlers.get(env);
        if (!handler) {
          handler = createBff(env, { ...dependencies, assets: (asset) => env.ASSETS.fetch(asset),
            rateLimit: async (key: string, policy: RatePolicy) =>
              (await (policy === 'authorization' ? env.AUTH_LIMIT : env.TOKEN_LIMIT).limit({ key })).success });
          handlers.set(env, handler);
        }
        return handler(request, { ip: request.headers.get('cf-connecting-ip') ?? 'unknown' });
      } catch {
        return Response.json({ error: 'deployment_not_configured' }, { status: 503,
          headers: { 'cache-control': 'no-store', 'x-content-type-options': 'nosniff' } });
      }
    },
  };
}

export default createWorker();
