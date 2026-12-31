import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { cpSync, mkdirSync, readFileSync, rmSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';

export function prepareOcr(root = fileURLToPath(new URL('../', import.meta.url))) {
  const output = join(root, 'apps/desktop/public/ocr');
  const modules = join(root, 'apps/desktop/node_modules');
  for (const name of ['tesseract.js', 'tesseract.js-core'])
    assert.equal(JSON.parse(readFileSync(join(modules, name, 'package.json'), 'utf8')).version, '7.0.0', `Wrong ${name} version`);
  const models = [
    { file: 'fra.traineddata', sha256: 'ced037562e8c80c13122dece28dd477d399af80911a28791a66a63ac1e3445ca', label: 'French' },
    { file: 'eng.traineddata', sha256: '7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2', label: 'English' },
  ];
  mkdirSync(output, { recursive: true });
  for (const { file, sha256, label } of models) {
    const source = join(root, 'resources/tesseract-fra', file);
    assert.equal(createHash('sha256').update(readFileSync(source)).digest('hex'), sha256, `${label} OCR model is invalid`);
    cpSync(source, join(output, file));
  }
  cpSync(join(modules, 'tesseract.js/dist/worker.min.js'), join(output, 'worker.min.js'));
  cpSync(join(modules, 'tesseract.js/dist/worker.min.js.LICENSE.txt'), join(output, 'worker.min.js.LICENSE.txt'));
  for (const variant of ['', '-simd', '-relaxedsimd']) {
    rmSync(join(output, `tesseract-core${variant}.wasm.js`), { force: true });
  }
  for (const variant of ['-lstm', '-simd-lstm', '-relaxedsimd-lstm']) {
    const name = `tesseract-core${variant}.wasm.js`;
    cpSync(join(modules, 'tesseract.js-core', name), join(output, name));
  }
  cpSync(join(root, 'resources/tesseract-fra/licenses'), join(output, 'notices'), { recursive: true });
  cpSync(join(root, 'resources/tesseract-fra/README.md'), join(output, 'README.md'));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) prepareOcr();
