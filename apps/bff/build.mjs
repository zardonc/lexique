import { build } from 'esbuild';
import { mkdir, readFile, writeFile } from 'node:fs/promises';

await mkdir('dist', { recursive: true });
for (const [entry, outfile, platform] of [
  ['src/node-entry.ts', 'dist/node.mjs', 'node'], ['src/worker.ts', 'dist/worker.mjs', 'browser'],
]) {
  await build({ entryPoints: [entry], outfile, platform, format: 'esm', target: 'es2022', bundle: true,
    minify: false, sourcemap: false, legalComments: 'eof' });
}
await writeFile('public/fixture.wasm', new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0]));
const license = await readFile(new URL('./node_modules/oauth4webapi/LICENSE.md', import.meta.url), 'utf8');
await writeFile('dist/THIRD-PARTY-NOTICES.md', `# oauth4webapi 3.8.9\n\n${license}`);
