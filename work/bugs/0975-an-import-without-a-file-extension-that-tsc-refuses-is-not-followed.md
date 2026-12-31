# Bug 0975: an import without a file extension that `tsc` refuses is not followed, in silence

## Status

- **State:** Draft — reproduced on `main` (2608c442) and on published eess-ts 1.0.5, 2026-12-23; no red test, not
  fixed.
- **Severity:** Medium — an honesty gap, not a false green by the board's scale: in every form measured where
  eess-ts does not follow the import, `tsc`'s own program does not hold the file either, and `tsc` fails
  (`TS2307`, `TS2835`) unless the import is under `// @ts-ignore`. Where `tsc` resolves the import, eess-ts
  follows it. What is missing is the word: the file left the project at 1.0 and nothing names the import that
  resolves to nothing.
- **Origin:** the work on [bug 0910](./fixed/0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md),
  reported for an import through a `paths` alias. Measured here: a relative import without an extension does the
  same, so the alias is not the cause.
- **Reported:** 2026-12-23

## Symptom

The tsconfig is `{ "compilerOptions": { "strict": true, "noEmit": true, "module": <module>, "paths": { "@lib/*":
["./lib/*"] } }, "include": ["src"] }`, `lib/bad.ts` calls `eval`, `src/uses.ts` imports `bad` and calls it, and
the rule is `functions(p).should().notContain(call('eval'))`. "Reports" is the finding in `lib/bad.ts`:

| `module`, `package.json`                        | the import in `src/uses.ts` | eess-ts `main` and 1.0.5 | eess-ts 0.16.0 | `tsc` 5.9        |
| ----------------------------------------------- | --------------------------- | ------------------------ | -------------- | ---------------- |
| `nodenext`, `"type": "module"`                  | `'@lib/bad'`                | **passes**               | reports        | `TS2307`, exit 2 |
| `node16`, `"type": "module"`                    | `'@lib/bad'`                | **passes**               | reports        | `TS2307`, exit 2 |
| `nodenext`, `"type": "module"`                  | `'../lib/bad'`              | **passes**               | reports        | `TS2835`, exit 2 |
| `nodenext`, `"type": "module"`, `// @ts-ignore` | `'@lib/bad'`                | **passes**               | reports        | exit 0           |
| `nodenext`, `"type": "module"`                  | `'@lib/bad.js'`             | reports                  | reports        | exit 0           |
| `nodenext`, `"type": "module"`                  | `'../lib/bad.js'`           | reports                  | reports        | exit 0           |
| `nodenext`, `"type": "commonjs"`                | `'@lib/bad'`                | reports                  | reports        | exit 0           |
| `nodenext`, no `package.json`                   | `'@lib/bad'`                | reports                  | reports        | exit 0           |
| `esnext` with `"moduleResolution": "bundler"`   | `'@lib/bad'`                | reports                  | reports        | exit 0           |
| `commonjs` with `"moduleResolution": "node10"`  | `'@lib/bad'`                | reports                  | reports        | exit 0           |

`main`'s build and the published 1.0.5 give the same column. Stock 8595143: as reported, not run
(`native/eess-stock` is not set up in this worktree); eess-ts 0.16.0, the last release before 1.0, was run in
its place, with its own ts-morph.

## Reproduction

A row of the table, in a folder where eess-ts is installed:

```js
// node rule.mjs <folder of the project>
import { project, functions, call } from '@nielspeter/eess-ts'
import { join, resolve } from 'node:path'
const p = project(join(resolve(process.argv[2]), 'tsconfig.json'))
functions(p).should().notContain(call('eval')).check()
```

and `npx tsc -p <folder of the project>` beside it.

## Root cause

It is a decided reading, not a slip. Under `node16` and `nodenext` the engine resolves an import in the mode of
its file, as TypeScript's own program does (`file_mode`, `native/crates/eess-ts-native/src/project.rs:620`): a
`.ts` file of a `"type": "module"` package is an ES module, and in that mode no extension is added to what the
import names (`native/crates/eess-ts-native/src/project/esm.rs:6`). So `'@lib/bad'` names `lib/bad`, which is no
file, and the import resolves to nothing. `lib` is outside `include`, so nothing else takes `lib/bad.ts` in.

The engine before 1.0 read every import in CommonJS mode, whatever its file, because ts-morph makes its files
with no module format: there an extension is added and `lib/bad.ts` is found. The change is recorded as a
decided answer (`native/conformance/cases/host/decided.json:461`) and named in
[the guide to 1.0](../../docs/migrating-to-1.0.md), under "Findings that can change": "An ES module's imports
resolve as TypeScript resolves them under `node16` and `nodenext` … Every rule over imports follows."

What the guide does not say is this case: a file only such an import reaches is no longer a file of the project,
so rules that have nothing to do with imports (the `eval` rule above) stop judging it.

## Why it matters

A project with such an import does not compile, so a build that runs `tsc` is red before any rule is asked. Two
kinds of project still run it: one that never runs `tsc` with these options (it runs through a bundler or a
loader that follows `paths` and adds extensions, and keeps `nodenext` in the tsconfig eess-ts reads), and one
that silences the error (`// @ts-ignore`, row 4, where `tsc` exits 0). In both the file is code that runs, a
rule over it passed judgement before 1.0, and now passes over it with no word. An import that resolves to
nothing is silent by design (it may name a `.css` file), which is why this is beside
[bug 0959](./0959-an-import-into-a-folder-that-may-not-be-entered-is-an-import-of-nothing.md): there the
resolver cannot see whether the file is there, here it sees that the name as written is not.

**Added 2026-12-30: an import with no `paths` entry behind it, under a rule of imports.** On `@nielspeter/eess-ts` 1.3.0 (`@nielspeter/eess` 1.2.0, from npm): `src/ui/page.ts` begins
with `// @ts-nocheck` and imports `'@db/client'`, for which the tsconfig has no `paths`; `src/db/client.ts` is there. The rule "`src/ui/**` does
not import `src/db/**`" is green and nothing is said; `tsc` exits 0. The same slip in Python (`from appp.db import client`) is red under
eess-py 1.1.2 (`eess` 1.2.0, from PyPI): "what `from appp.db import client` imports is not known: `appp.db` is neither a module of the project nor installed in this
environment", which nothing lowers. eess-py says of an import that it cannot place what this record asks eess-ts to say.

**Added 2026-12-31: which conditions say something, and how often it happens.** Run on a build of this repository of the same day (eess-ts 1.5.0 and what was merged after it). `src/db/client.ts` is there and imports `src/b/index.ts`; `src/b/index.ts` holds the import of the row, and each rule forbids that `src/b` depends on `src/db`:

| the import in `src/b/index.ts`         | `beFreeOfCycles`, `respectLayerOrder`, `notDependOn` | `notImportFrom('src/db/**')`     | `onlyImportFrom('src/b/**')` | `tsc`                                                         |
| -------------------------------------- | ---------------------------------------------------- | -------------------------------- | ---------------------------- | ------------------------------------------------------------- |
| `'../db/client.js'`, which resolves    | find it                                              | finds it                         | finds it                     | passes                                                        |
| `'../db/clinet.js'`, no such file      | **pass, in silence**                                 | finds it, by the path as written | finds it                     | `TS2307`; passes with `@ts-nocheck`, or as `import '…'` alone |
| `'@db/client'`, with no `paths` for it | **pass, in silence**                                 | **passes, in silence**           | finds it                     | `TS2307`; passes with `@ts-nocheck`                           |

In the same case eess-py 1.2.0 says "what `from app.dbb import x` imports is not known" under `not_import` and `only_import`, and under `be_free_of_cycles` where the import may close a cycle.

How often, in four real projects as they are, under twelve of their own tsconfig files (2,821 files, 13,351 imports; by TypeScript's own resolution, where a name of Node's own does not count):

| what does not resolve                                                | imports |
| -------------------------------------------------------------------- | ------- |
| a file of the project's own, by a path or by an alias                | **0**   |
| a path inside an installed package, all of them in two `.d.ts` files | 39      |
| a package whose types are not there, imported for its styles         | 4       |
| a `.css` file                                                        | 7       |

## Fix

Not decided. The reading itself stays: it is TypeScript's, and where `tsc` resolves, eess-ts follows. Open is
whether the engine says something where an import of a project's own file resolves to nothing in ES module mode
and would resolve with an extension added, which is the case `tsc` names (`TS2835` "Did you mean './bad.js'?",
`TS2307`): a finding that names the import, or a line in the guide to 1.0 alone. That it is not known is no
pass ([ADR-009](../../adr/009-agent-first-failure-surfaces.md)); here it is known, and the file is not the
project's.

## Verification

- [ ] The decision is written down: a finding, or the guide's line and nothing more.
- [ ] If a finding: red test written first, through `.check()`, rows 1 to 4 of the table; rows 5 to 10 stay as
      they are, and an import that names no source file (`./x.css`) stays silent.
