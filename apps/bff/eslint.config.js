import config from '../desktop/eslint.config.js';
import globals from 'globals';

export default [...config, { ignores: ['dist/**', '.wrangler/**'] }, {
  files: ['**/*.mjs'],
  languageOptions: { globals: { ...globals.browser, ...globals.node } },
}];
