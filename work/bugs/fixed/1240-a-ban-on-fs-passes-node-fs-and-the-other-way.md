# Bug 1240: a ban on `fs` passes `node:fs`, and a ban on `node:fs` passes `fs`

## Status

- **State:** Fixed — 2026-12-30, on `a-ban-on-fs-finds-node-fs`: an import of a module of Node's own is asked by both its names. Reproduced through `eess-ts check` on `@nielspeter/eess-ts` 1.3.0 (`@nielspeter/eess` 1.2.0, `eess-binding` 1.4.0, from npm, TypeScript 5.9, Node 24).
- **Severity:** High. **A false green**, in released code, of a plain rule: "the domain reads no files". No project is known to have been passed by it; the two spellings name one module, and a file may write either.
- **Origin:** self-found · the comparison of eess-ts and eess-py, 2026-12-30
- **Reported:** 2026-12-30 · **Fixed:** 2026-12-30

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

An import of a module of Node's own is asked by both names, whichever it writes, at the one place where an import meets a glob (`Context::target`, `native/crates/eess-ts-native/src/eval.rs`). So it holds for `importFrom()` and `notImportFrom()` as filters, for the conditions `notImportFrom()`,
`onlyImportFrom()`, `onlyHaveTypeImportsFrom()` and `dependOn()`, and for `restrictedPackages`. A `!` negates over both names. (Since [bug 1279](./1279-a-ban-on-the-folder-events-is-red-for-node-events.md) the name that the file does not write is asked only of a glob that names the module: `**/events/**` is a folder.) A finding names the import as it is written, and its identity is unchanged. The check that tells a glob that is misread ([bug 1131](../1131-braces-around-names-that-a-glob-misreads-pass-over-those-folders.md)) asks by both names too.

What was decided:

- **`fs` says nothing of `fs/promises`.** The name is a glob over what an import writes, and `'knex'` passes `knex/lib/client` in the same way. eess-py's `modules_named("os")` has `os.path` too, but that is a module's name with what is below it, and no glob. To cover it for Node's modules alone would give one word two meanings, and
  `onlyImportFrom('path')` would let `path/win32` in. `'fs/**'` finds all four names. That a ban on a name passes what is below it in silence is [bug 1250](../1250-a-ban-on-a-package-passes-what-is-below-it-and-says-nothing.md).
- **The names stand in the engine** (`native/crates/eess-ts-native/src/node_names.rs`): `module.builtinModules` of Node 24.22.0. The engine has no Node, and by [ADR-027](../../../adr/027-every-host-language-writes-every-dialect.md) a rule may be written where there is none to ask. The list hardly ages, for Node gives its newer modules the prefixed name alone,
  and a test holds it against the Node that runs it. [ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) took Python's list from the interpreter, which is there whenever eess-py runs.
- **The modules with the prefix alone** (`node:test`, `node:sea`, `node:sqlite`) have one name. `'test'` is a package.
- **A package of a built-in's name.** Code for a browser uses npm's `buffer`, `events` or `process` on purpose, and a bundler takes the package. "Browser code uses no module of Node's" (`'node:*'`) is not to report it. So a bare name is the package where the nearest `package.json` asks for it (`dependencies`, `devDependencies`, `peerDependencies`,
  `optionalDependencies`), and has one name. A package that lies in `node_modules` for another's sake does not count: Node's own is meant there. `util/` is the package, and `node:util` is Node's, wherever they are written.
  - Counted: none of the 64 bare imports of a Node name in 108 configurations, and none of the 91 `package.json` files of their repositories, asks for such a package. Of 3,024 installed packages 8 do, by 11 names. 6 of these they import bare, 5 of them in packages with a `browser` field, and 5 as `string_decoder/`.
  - What stays silent is a server that asks for `events`, or for `fs` or `path` by mistake, and gets Node's own by the bare name. `notImportFrom('fs')` finds it, and `'node:*'` passes it, as in 1.4.0.
- **A name that leads to a file of the project**, by an alias or a `baseUrl` (`constants`, `events`), is that file and has one name.

A word for "any module of Node's own" is another matter, and is asked in [proposal 047](../../proposals/047-ts-a-call-by-its-import-and-a-target-by-its-kind.md).

## Verification

- [x] Red test written first, through `rule.violations()`: `packages/ts/tests/a-module-of-node-has-two-names.test.ts`, 51 tests, 26 of the first 43 red before. Nineteen lists of globs, each as a filter and as a condition both ways, then the preset, the words of a finding, and a glob that is misread. The other 17 say what must not change.
- [x] `node:test` is not found by a ban on `test`, nor the package `test` by a ban on `node:test`.
- [x] Each of the 68 modules that the Node at hand has by two names, and each of the four it has by one.
- [x] Over 108 configurations of 25 projects: a ban on `fs` found 26 imports and finds 815, one on `node:fs` found 800 and finds the same 815, and `node:*` found 3,367 and finds 3,492. Every new find names a module of Node's own, and no find is gone. 8 of 22 repositories write both names.
- [x] Seventeen breaks, each red against that file: either name not asked, the names of an alias's file, a name missing from the list and one too many, `util/` taken for Node's, a `!` over one name alone, the misread glob, and of what a `package.json` asks for: not read, read for `node:buffer` too, by the whole name, from every folder above, one list left out.
- [x] A package that is asked for, and one that only another one brought, under `bundler`, by each of the four lists, and by the nearest `package.json` alone.
- [x] What each name finds is said in `docs/modules.md` and in the changeset.

Deferred: none
