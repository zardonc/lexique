import { invokeJson, JsonEntry } from '../../../../scripts/wasm-json.mjs';
export { JsonEntry };

export class LearningCore {
  private constructor(private readonly instance: WebAssembly.Instance) {}
  static async load() {
    const response = await fetch(new URL('./lexique_core.wasm', import.meta.url));
    if (!response.ok) throw new Error(`Learning core could not load (${response.status})`);
    const module = await WebAssembly.compile(await response.arrayBuffer());
    if (WebAssembly.Module.imports(module).length) throw new Error('Learning core must have no host imports');
    return new LearningCore(await WebAssembly.instantiate(module, {}));
  }
  call<T>(entry: JsonEntry, input: unknown): T {
    return this.bytes(entry, new TextEncoder().encode(JSON.stringify(input)));
  }
  bytes<T>(entry: JsonEntry, input: Uint8Array): T {
    let output: unknown;
    try { output = invokeJson(this.instance, entry, input); }
    catch (cause) {
      if (entry === JsonEntry.buildOperation && cause instanceof Error && cause.message === 'Input exceeds entry byte limit') throw new Error('This note is too large to synchronize. Reduce its text or examples.');
      throw new Error(`Learning core entry ${entry} failed: ${cause instanceof Error ? cause.message : String(cause)}`, { cause });
    }
    const result = output as { readonly Ok?: T; readonly Err?: string };
    if ('Err' in result) throw new Error(result.Err);
    if (!('Ok' in result)) throw new Error('Learning core returned no result');
    return result.Ok!;
  }
}
