# Bug 1172: after a reset a rule still judges the types from before the edit, and `check --watch` says it passes

## Status

- **State:** Fixed — 2026-12-29, on the branch `a-reset-reads-types-from-the-files-as-they-are`: after `resetProjectCache()` TypeScript's program is used again only where the kernel says that every path it was read from is as it was.
- **Severity:** High. **A false green, in released code**, in eess-ts since 1.0.0.
- **Origin:** self-found, comparing older releases of eess-ts on a newer engine, 2026-12-29.
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

`a()` returns what `b.ts` exports, and a rule says that every function returns a number:

```ts
// src/b.ts
export const b: number = 1
// src/a.ts
import { b } from './b.js'
export function a() {
  return b
}
```

`eess-ts check arch.rules.mjs --watch` passes. `b.ts` is saved with `export const b: string = 'two'` while it watches:

| run                             | eess-ts 1.1.0 and 1.2.0              |
| ------------------------------- | ------------------------------------ |
| the watch, after the edit       | `✓ 1 rule across 1 file · 0 failing` |
| the same command, started again | 1 violation                          |

A rule whose own function follows the import (`getModuleSpecifierSourceFile()`) is refused instead, by "`b.ts` in TypeScript's program differs from its view", at every
run until the watch is started again.

**Who else meets it.** The watch calls `resetProjectCache()` between two runs, and a test suite calls it in `afterEach`, the other use its documentation names. A suite that
writes its fixture files again at the same path then has a test judged by the types of an earlier one.

## Root cause

`resetProjectCache()` clears every cache registered with it. TypeScript's program was in none: `programs` (`packages/ts/src/native-checker.ts`) kept it by its tsconfig's path in
a `WeakRef`, so the old one was read for as long as the garbage collector left it. With a forced collection between the edit and the run the answer is right, which is
why it comes and goes.

**Two more stores were not told of the reset**, found by asking all of them:

- **A tsconfig's options** (`optionsByTsconfig`), kept by the tsconfig's path and own text. `getCompilerOptions()` went on answering the options of the old base after the one it
  `extends` was edited.
- **The list of a held project's files** (`pathUniverse()`), kept by the project object. For a caller who holds one `project()` over a reset it lacked a file added since, while
  `getSourceFiles()` had it. `agentGuardrails` judges its `ruleFiles` by that list.

## Fix

**The program is asked for, not dropped.** A suite resets after each test, most often with nothing changed, and to read TypeScript's own lib files again is most of a small
project's cost:

| processor time of a rule on types after a reset, nothing changed | as it was   | always read again | as mended   |
| ---------------------------------------------------------------- | ----------- | ----------------- | ----------- |
| two files                                                        | 9–10 ms     | 385–680 ms        | 9–10 ms     |
| `packages/crossvalidate`                                         | 2.24–2.37 s | 4.80–5.78 s       | 2.52–2.58 s |
| the most memory held, `packages/crossvalidate`                   | 535 MB      | 1,205 MB          | 532 MB      |

So everything a program is read from goes through one record, `DiskRead` (`packages/ts/src/native-disk-read.ts`), which stamps each path before it is read: a file, a file that is
not there, a folder's entries, a link. After a reset the kernel judges the stamps by the family's one rule for a read (its `derived` operation, [bug 0832](./0832-a-first-host-read-misses-a-change-made-just-after-the-host-began.md)),
as eess-py's host has it do. A file written less than two seconds before it was read is never trusted, so a suite that writes its files anew has them read anew. Another
working directory, another TypeScript, or an engine that does not answer: the program is made again.

**Where it does cost more:** files younger than two seconds. Eight tests over files each wrote just before took 1.9 s of processor time and take 2.8 s, by the review's run. And of
`packages/crossvalidate` in the table, some 0.2 s is the asking itself.

The other two stores are emptied by the reset.

**So that a new store is not forgotten:** `packages/ts/tests/core/every-store-outlives-a-reset-for-a-reason.test.ts` reads every module-level store of eess-ts and the kernel off
the source. The reset reaches it, or the test names why it may stay. It found no fourth.

### What stays

- **A project held over the reset whose `_project` was read** is judged as it was when it was read, for syntax as for types, and `check --watch` says `✓` over the edit: [bug 1179](../1179-a-project-held-over-a-reset-is-judged-as-it-was-when-its-ts-morph-project-was-read.md).
- Without a reset, the options and the held project's list are as they were read: [bug 0834](../0834-eess-ts-keeps-a-tsconfigs-options-past-an-edit-of-what-it-extends.md) for the options.
- The census does not read eess-md or eess-mermaid: [bug 0176](../0176-no-census-requires-a-cache-to-be-resettable.md) stays open for them.

## Verification

- [x] Red first through the command: `packages/ts/tests/cli/watch-judges-the-types-after-an-edit.test.ts` · `it('reports the rule the edit broke')` said `✓ … 0 failing` over the edit.
- [x] Red first through `resetProjectCache()`: `packages/ts/tests/a-reset-reads-the-files-as-they-are.test.ts`, seven tests: the type, one whose text is as long as before, a function that
      follows the import, a file added and one removed, a `workspace()`, the base of a tsconfig, and a held project's files.
- [x] Neither waits for the garbage collector: each holds the type it was handed, and by it the old program. And the files are two seconds old when first read, so
      the rule for a fresh file does not hide an edit that is missed.
- [x] A program is kept where nothing changed (`it('keeps the program where no file changed: a type is the object it was')`), and each way a path is asked is held to the disk (six tests of `DiskRead`).

Deferred: a held project's ts-morph project → [bug 1179](../1179-a-project-held-over-a-reset-is-judged-as-it-was-when-its-ts-morph-project-was-read.md); a tsconfig's options without a reset → [bug 0834](../0834-eess-ts-keeps-a-tsconfigs-options-past-an-edit-of-what-it-extends.md); the other dialects' stores → [bug 0176](../0176-no-census-requires-a-cache-to-be-resettable.md).
