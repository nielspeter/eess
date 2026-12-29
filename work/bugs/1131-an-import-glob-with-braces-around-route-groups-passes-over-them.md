# Bug 1131: an import glob with braces around route groups passes over them

## Status

- **State:** Draft. Reproduced on `@nielspeter/eess-ts` 1.0.7 as released (from npm, TypeScript 5.9.3, Node 24) and on the branch that fixes [bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md), which does not reach it. No red test written.
- **Severity:** Medium — **false green**, in released code, and silent: the rule examines the module, finds nothing, and the module imports a file of the folder. It was High while it held the glob over an alias as well (`'@/app/(staff)/**'`), which an author writes by copying an import; that part closed with [bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md). What is left needs a group or braces written around a name that itself needs escaping, no project is known to hold one, and one glob for each folder says the same and is caught. The guide says so.
- **Origin:** review · reading the fix of [bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md) before its pull request, 2026-12-28
- **Reported:** 2026-12-28

## Symptom

`src/app/(shop)/home/page.tsx` imports a file of `src/app/(staff)`. Rules over that one file:

| the condition                                                       | 1.0.7                   | with that fix              |
| ------------------------------------------------------------------- | ----------------------- | -------------------------- |
| `notImportFrom('src/app/(staff)/**')`                               | examined 1, found 0     | the misread glob's finding |
| `notImportFrom('src/app/{(staff),(admin)}/**')`                     | **examined 1, found 0** | **examined 1, found 0**    |
| `notImportFrom('src/app/(s*)/**')`                                  | **examined 1, found 0** | **examined 1, found 0**    |
| `notImportFrom('src/app/\\(staff\\)/**', 'src/app/\\(admin\\)/**')` | examined 1, found 1     | examined 1, found 1        |

The project of [bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md)'s Reproduction shows it, with these globs in place of its list.

## Root cause

A level of a glob is read as text whole or as a pattern whole (`native/crates/eess-ts-native/src/misread.rs`), and
nothing is called `{(staff),(admin)}` or `(s*)`. The glob's own reading of the braces is right; what it reads inside
them, `(staff)`, is a group again.

## Fix

Not built; the direction only. For braces, each alternative is a glob of its own and can be asked by itself, and the
finding then gives the escaped form of that alternative. `(s*)`, a wildcard inside a name that needs escaping, has no
literal reading; whether it can be told from a group that is meant is to be decided, and it may stay a limit the guide
states.

## Verification

- [ ] Red test written first, through `rule.violations()`: `notImportFrom('src/app/{(staff),(admin)}/**')` over a module that imports a file of `src/app/(staff)` does not pass; red today.
- [ ] The escaped form it names finds the import, in the same test, and a group that is meant (`src/{core,probe}/**`) is left alone.
- [ ] `docs/core-concepts.md`, "A folder whose name holds glob characters", no longer says that braces around such names are not caught.
