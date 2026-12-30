# Bug 1240: a ban on `fs` passes `node:fs`, and a ban on `node:fs` passes `fs`

## Status

- **State:** Draft. Reproduced through `eess-ts check` on `@nielspeter/eess-ts` 1.3.0 (`@nielspeter/eess` 1.2.0, `eess-binding` 1.4.0, from npm, TypeScript 5.9, Node 24). No red test is written.
- **Severity:** High. **A false green**, in released code, of a plain rule: "the domain reads no files". No project is known to have been passed by it; the two spellings name one module, and a file may write either.
- **Origin:** self-found · the comparison of eess-ts and eess-py, 2026-12-30
- **Reported:** 2026-12-30

## Symptom

`src/domain/a.ts` imports `readFileSync` from `'node:fs'`, `src/domain/b.ts` imports it from `'fs'`:

| the rule                                                            | finds                                   |
| ------------------------------------------------------------------- | --------------------------------------- |
| `resideInFolder('src/domain/**').should().notImportFrom('fs')`      | `b.ts` alone                            |
| the same with `notImportFrom('node:fs')`                            | `a.ts` alone                            |
| the same with `notImportFrom('fs', 'node:fs')`                      | both                                    |
| `resideInFile('src/domain/b.ts').should().onlyImportFrom('node:*')` | `b.ts`: a **false red**, `imports "fs"` |
| `resideInFile('src/domain/a.ts').should().onlyImportFrom('fs')`     | `a.ts`: a **false red**                 |

The filter `importFrom('fs')` and `restrictedPackages: { 'src/infra/**': ['fs'] }` of `layeredArchitecture()` read it the same way:
each finds `b.ts` and passes `a.ts`. No page says to write both.

## Reproduction

The two files, a tsconfig with `"module": "nodenext"` and `"types": ["node"]`, and:

```ts
import { project, modules } from '@nielspeter/eess-ts'
const p = project('tsconfig.json')
const domain = () => modules(p).that().resideInFolder('src/domain/**').should()
export default [
  domain().notImportFrom('fs').rule({ id: 'fs', because: 'x' }),
  domain().notImportFrom('node:fs').rule({ id: 'node:fs', because: 'x' }),
]
```

## Root cause

An import that leads to no file of the project is compared by its text and by nothing else
(`candidates_for`, `native/crates/eess-ts-native/src/eval.rs:1893`): `'node:fs'` gives the one candidate `node:fs`, which the
glob `fs` does not match. That Node gives both spellings one module is nowhere in the engine.

## Fix

Not designed; a direction. An import of a module of Node's own is asked by both spellings, so that each glob above finds each file.
What has to be decided first:

- where the list of Node's modules comes from: the host's `node:module` (`builtinModules`), or data the engine ships, which ages. [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) took Python's list from the interpreter;
- the modules that have the prefixed spelling alone (`node:test`, `node:sqlite`): there the bare word is a package, and stays one;
- a project that has a package of a built-in's name (`punycode`, `buffer`) and imports it by a path that Node resolves to the package (`'punycode/'`).

A word for "any module of Node's own" is another matter, and is asked in [proposal 047](../proposals/047-ts-a-call-by-its-import-and-a-target-by-its-kind.md).

## Verification

- [ ] Red test written first, through `rule.violations()`: the five rows of the table, and the filter and the preset.
- [ ] `node:test` is not found by a ban on `test`.
- [ ] What each spelling finds is said in `docs/modules.md`, and in the changeset: a rule that passed may be red.

Deferred: none
