import eslint from '@eslint/js'
import tseslint from 'typescript-eslint'
import prettierConfig from 'eslint-config-prettier'

export default tseslint.config(
  {
    ignores: [
      '**/dist/**',
      '**/coverage/**',
      '**/tests/fixtures/**',
      '**/parser/generated/**',
      'docs/.vitepress/**',
    ],
  },
  eslint.configs.recommended,
  tseslint.configs.recommendedTypeChecked,
  {
    languageOptions: {
      parserOptions: {
        projectService: true,
        tsconfigRootDir: import.meta.dirname,
      },
    },
  },
  {
    files: ['packages/*/src/**/*.ts', 'packages/*/tests/**/*.ts'],
    rules: {
      '@typescript-eslint/no-explicit-any': 'error',
      '@typescript-eslint/no-unused-vars': ['error', { argsIgnorePattern: '^_' }],
      '@typescript-eslint/consistent-type-imports': 'error',
      'no-console': ['error', { allow: ['warn', 'error'] }],
    },
  },
  // Plan 0413: the one worker module eess-mermaid runs untransformed, so it is plain JavaScript.
  // No tsconfig includes it, so it is linted without the type-checked rules. Named, not globbed:
  // another `.mjs` under a package's src/ fails to lint rather than slipping past ADR-005.
  {
    files: ['packages/mermaid/src/mermaid-js/mermaid-worker.mjs'],
    ...tseslint.configs.disableTypeChecked,
  },
  // The binding's loader (packages/binding/src): CommonJS, as napi's loaders are, and its declarations
  // as napi-rs generates them. No tsconfig includes them, so they are linted without the type-checked
  // rules. Named, not globbed, as above.
  {
    files: [
      'packages/binding/src/load.cjs',
      'packages/binding/src/index.js',
      'packages/binding/src/index.d.ts',
    ],
    ...tseslint.configs.disableTypeChecked,
    languageOptions: {
      ...tseslint.configs.disableTypeChecked.languageOptions,
      sourceType: 'commonjs',
      globals: { require: 'readonly', module: 'writable', process: 'readonly' },
    },
    // A CommonJS loader loads the library with `require`: there is no other way to load a `.node`.
    rules: {
      ...tseslint.configs.disableTypeChecked.rules,
      '@typescript-eslint/no-require-imports': 'off',
    },
  },
  prettierConfig,
)
