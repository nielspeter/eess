# Bug 1182: under `moduleResolution: bundler` an import of `./x.ts` does not lead to `x.d.ts`

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.2.0; 0.16.0 follows it. No red test is written.
- **Severity:** Medium. A false green: `notImportFrom('**/x.d.ts')` does not find the import. It needs an import with `.ts` in it and a declaration file with no `x.ts` beside it, which a package's own declaration files have and a project's sources seldom do.
- **Origin:** self-found · 6,251 installed declaration files read for [bug 1165](./fixed/1165-in-a-declaration-file-what-is-exported-without-the-word-is-told-as-not-exported.md), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

`src/only.d.ts` stands alone, and a module holds `import type { only } from './only.ts'`. Does `notImportFrom('**/only.d.ts')` find it:

| the import    | 0.16.0, `bundler` | 1.2.0, `bundler` | 1.2.0, `node16`, `node10`, `classic` |
| ------------- | ----------------- | ---------------- | ------------------------------------ |
| `./only.ts`   | yes               | **no**           | yes                                  |
| `./only.js`   | yes               | yes              | yes                                  |
| `./only.d.ts` | yes               | yes              | yes                                  |

An `export * from './only.ts'` leads nowhere either, so `haveMaxExports()` counts none of its names: a package at hand is written so throughout, and 0.16.0 counts more than 21 exports there.

## Root cause

By reading: the resolver's table of what an extension in a name stands for (`extension_alias` in `native/crates/eess-ts-native/src/project.rs`) has a row for `.js`, `.jsx`, `.mjs` and `.cjs`, and none for `.ts`. The table that
`project/typescript_first.rs` uses has one: `.ts`, `.tsx`, `.d.ts`.

## Fix

Not built. The rows for `.ts`, `.tsx`, `.mts` and `.cts`, as TypeScript has them.

## Verification

- [ ] Red test written first, through the public door: the table above, and the other three extensions.
- [ ] What each import of the tsconfigs at hand leads to, before and after.

Deferred: none
