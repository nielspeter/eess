# Bug 1131: braces around names that a glob misreads pass over those folders

## Status

- **State:** Draft. Reproduced on `@nielspeter/eess-ts` 1.0.7 as released (from npm, TypeScript 5.9.3, Node 24) and with the fixes of [bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md), [bug 1142](./fixed/1142-a-slice-or-layer-whose-glob-misreads-a-folders-name-is-empty-and-says-nothing.md) and [bug 1126](./fixed/1126-a-folder-glob-that-ends-in-a-wildcard-level-leaves-out-the-files-directly-in-each-folder.md), which do not reach it. No red test written.
- **Severity:** Medium — **false green**, in released code, and silent. It was High while it held the glob over an alias as well (`'@/app/(staff)/**'`), which an author writes by copying an import; that part closed with [bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md). What is left needs a pattern written around a name that itself needs escaping. No project is known to hold one, and one glob for each folder says the same and is caught.
- **Origin:** review · reading the fix of [bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md) before its pull request, 2026-12-28; the enforcement review of pull request 519, 2026-12-29
- **Reported:** 2026-12-28

## Symptom

`src/app/(shop)/home/page.tsx` imports a file of `src/app/(staff)`. An import condition over that one file:

| the condition                                                       | 1.0.7                   | with those fixes           |
| ------------------------------------------------------------------- | ----------------------- | -------------------------- |
| `notImportFrom('src/app/(staff)/**')`                               | examined 1, found 0     | the misread glob's finding |
| `notImportFrom('src/app/{(staff),(admin)}/**')`                     | **examined 1, found 0** | **examined 1, found 0**    |
| `notImportFrom('src/app/(s*)/**')`                                  | **examined 1, found 0** | **examined 1, found 0**    |
| `notImportFrom('src/app/\\(staff\\)/**', 'src/app/\\(admin\\)/**')` | examined 1, found 1     | examined 1, found 1        |

They do the same in a slice's glob, and beside a live glob in a selection. The project of [bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md)'s
Reproduction shows them, with these globs in place of its list.

## Root cause

A level of a glob is read as text whole or as a pattern whole (`native/crates/eess-ts-native/src/misread.rs`), and nothing is
called `{(staff),(admin)}` or `(s*)`. The glob's own reading of the braces is right; what it reads inside them, `(staff)`, is
a group again.

## What closed since (2026-12-29)

Four forms this record held are read now, in the same branch as [bug 1126](./fixed/1126-a-folder-glob-that-ends-in-a-wildcard-level-leaves-out-the-files-directly-in-each-folder.md), for they are asked at the same
sites. Each was red first in `packages/ts/tests/core/a-glob-that-misreads-a-folders-name.test.ts`:

- one glob of `or(…)`, and one of several `inFolder(…)` calls of a smells detector, beside one that matches: each glob is
  asked by itself, whatever the others match. Only of the project's own files: a folder outside it can be in no selection;
- a leading `./` of an import's glob, `'./src/app/(staff)/**'`;
- a name with a parameter of one letter, `(.)[q]`.

**Added 2026-12-30.** A brace with one half that names a folder that is **not there** (`{domian,legacy}`) is silent too, in eess-ts's selections:
[bug 1221](./1221-eess-ts-says-nothing-of-a-brace-with-one-half-that-names-nothing.md). eess-py asks each half by itself since [bug 1241](./fixed/1241-a-brace-with-one-half-that-names-nothing-is-green.md). The direction is the same, and the two of eess-ts are best built together.

## Fix

Not built; the direction only. For braces, each alternative is a glob of its own and can be asked by itself; the finding then
gives the escaped form of that alternative. `(s*)`, a wildcard inside a name that needs escaping, has no literal reading; it
may stay a limit the guide states.

## Verification

- [ ] Red test written first, through `rule.violations()`: `notImportFrom('src/app/{(staff),(admin)}/**')` over a module that imports a file of `src/app/(staff)` does not pass; red today.
- [ ] The escaped form it names finds the import, and a group that is meant (`src/{core,probe}/**`) is left alone.
- [ ] `docs/core-concepts.md`, "A folder whose name holds glob characters", no longer names braces.
