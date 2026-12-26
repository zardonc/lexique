import { z } from 'zod';

const providerSchema = z.object({ provider: z.enum(['google_drive', 'onedrive']),
  client_id_hint: z.string().regex(/^[\w.…-]+$/u), login_enabled: z.boolean() });
const catalogSchema = z.object({ providers: z.array(providerSchema) });
export type ProviderHint = z.infer<typeof providerSchema>;
let catalog: Promise<readonly ProviderHint[]> | undefined;

async function fetchCatalog(): Promise<readonly ProviderHint[]> {
  const response = await fetch('/api/auth/providers', { credentials: 'same-origin', cache: 'no-store', redirect: 'error' });
  if (!response.ok) throw new Error(`Cloud provider discovery failed (${response.status})`);
  return catalogSchema.parse(await response.json()).providers;
}

export function providerHints(): Promise<readonly ProviderHint[]> {
  if (!catalog) catalog = fetchCatalog().catch((cause: unknown) => { catalog = undefined; throw cause; });
  return catalog;
}
