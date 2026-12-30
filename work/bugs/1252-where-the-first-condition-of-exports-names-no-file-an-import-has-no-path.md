# Bug 1252: where the first condition of `exports` that holds names no file, an import has no path

## Status

- **State:** Draft. Reproduced on the engine of `@nielspeter/eess-ts` 1.4.0 (`eess-binding` 1.5.0), TypeScript 5.9, Node 24. No red test is written.
- **Severity:** High. **A false green, in released code**, for every rule that needs the path: a glob on it, and `extend()` or `implement()` of what the package exports. `notImportFrom('@modelcontextprotocol/sdk/**')` is right, for it asks by the name that is written. One project of 25 at hand has it, in 5 imports.
- **Origin:** self-found · [bug 1251](./fixed/1251-a-package-typed-under-at-types-is-not-found-from-an-es-module.md), the comparison with TypeScript over real projects, 2026-12-30
- **Reported:** 2026-12-30

## Symptom

`@modelcontextprotocol/sdk` 1.32.2 says of everything below it:

```json
"./*": { "types": "./dist/esm/*.d.ts", "import": "./dist/esm/*", "require": "./dist/cjs/*" }
```

A project writes `import … from '@modelcontextprotocol/sdk/types.js'`. By `types` that is `types.js.d.ts`, which does not exist. TypeScript goes on to `import` and finds `types.d.ts`. The engine gives the import no path.

Measured, each with a package's own types and under `@types`:

| `exports`                                                            | ES module | CommonJS | `bundler`                     |
| -------------------------------------------------------------------- | --------- | -------- | ----------------------------- |
| `"./*"` as above                                                     | no path   | no path  | no path                       |
| `types` names no file, then `default`                                | no path   | no path  | no path                       |
| a list, whose first file does not exist                              | no path   | no path  | no path                       |
| `import` names a file with no types, then `types`                    | no path   | as TS    | as TS; no path under `@types` |
| `import` with a `types` that names no file, then `default`           | no path   | as TS    | no path                       |
| `import` names JavaScript with a declaration beside it, then `types` | as TS     | as TS    | as TS                         |

## Root cause

By reading, not checked. The resolver that the engine asks follows Node: the first condition that holds decides, and whether its file exists is asked after. TypeScript looks for the file at each condition that holds, and at each entry of a list, and goes on where there is none (`loadModuleFromTargetExportOrImport`).

## Fix

Not designed. The walk over a package's `exports` is the resolver's own. Either the engine walks `exports` itself, with TypeScript's rule, in all three resolutions, or the resolver is asked again without the condition that led nowhere. The second is the smaller, and may be asked only where the first answer is no file.

## Verification

- [ ] Red test written first, through the public door: the table above, with TypeScript's answer beside each.
- [ ] `@modelcontextprotocol/sdk/types.js` and `…/server/index.js` as the package is published.
- [ ] The imports of real projects before and after: no path that agrees with TypeScript changes.
