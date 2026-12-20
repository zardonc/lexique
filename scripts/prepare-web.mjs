import { copyFile, mkdir } from 'node:fs/promises';
const root = new URL('../', import.meta.url);
const output = new URL('apps/desktop/src/web/lexique_core.wasm', root);
await mkdir(new URL('.', output), { recursive: true });
await copyFile(new URL('target/wasm32-unknown-unknown/release/lexique_core.wasm', root), output);
