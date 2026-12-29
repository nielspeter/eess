# Bug 1131: some globs that misread a folder's name still pass

## Status

- **State:** Draft. Reproduced on `@nielspeter/eess-ts` 1.0.7 as released (from npm, TypeScript 5.9.3, Node 24) and on the branch that fixes [bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md) and [bug 1142](./fixed/1142-a-slice-or-layer-whose-glob-misreads-a-folders-name-is-empty-and-says-nothing.md), which do not reach these. No red test written.
- **Severity:** Medium — **false green**, in released code, and silent. It was High while it held the glob over an alias as well (`'@/app/(staff)/**'`), which an author writes by copying an import; that part closed with [bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md). What is left needs a rarer spelling: a pattern written around a name that itself needs escaping, a leading `./`, or one name escaped beside one that is not (where neither is, the rule is red and names both). No project is known to hold one.
- **Origin:** review · reading the fix of [bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md) before its pull request, 2026-12-28; the enforcement review of pull request 519, 2026-12-29; the table of [bug 1142](./fixed/1142-a-slice-or-layer-whose-glob-misreads-a-folders-name-is-empty-and-says-nothing.md)
- **Reported:** 2026-12-28

## Symptom

`src/app/(shop)/home/page.tsx` imports a file of `src/app/(staff)`. An import condition over that one file:

| the condition                                                            | 1.0.7                   | with those fixes           |
| ------------------------------------------------------------------------ | ----------------------- | -------------------------- |
| `notImportFrom('src/app/(staff)/**')`                                    | examined 1, found 0     | the misread glob's finding |
| `notImportFrom('src/app/{(staff),(admin)}/**')`                          | **examined 1, found 0** | **examined 1, found 0**    |
| `notImportFrom('src/app/(s*)/**')`                                       | **examined 1, found 0** | **examined 1, found 0**    |
| `notImportFrom('./src/app/(staff)/**')`                                  | **examined 1, found 0** | **examined 1, found 0**    |
| `notImportFrom('src/app/(.)[q]/**')`, over an import of `src/app/(.)[q]` | **found 0**             | **found 0**                |
| `notImportFrom('src/app/\\(staff\\)/**', 'src/app/\\(admin\\)/**')`      | examined 1, found 1     | examined 1, found 1        |

The braces and `(s*)` do the same in a slice's glob. `(.)[id]` and `(..)(..)[slug]` are caught: only a parameter of one letter
is not. And a selection that is live by another glob, over the five modules of `(shop)` and `(staff)`:

| the selection                                                                       | examined, 1.0.7 and now |
| ----------------------------------------------------------------------------------- | ----------------------- |
| `or(resideInFolder('src/app/\\(shop\\)/**'), resideInFolder('src/app/(staff)/**'))` | **3**                   |
| `smells.duplicateBodies(p).inFolder('src/app/\\(shop\\)/**', 'src/app/(staff)/**')` | **3**                   |
| either, with both names escaped                                                     | 5                       |

The project of [bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md)'s Reproduction shows them, with these globs in place of its list.

## Root cause

- **Braces, `(s*)`:** a level of a glob is read as text whole or as a pattern whole
  (`native/crates/eess-ts-native/src/misread.rs`), and nothing is called `{(staff),(admin)}` or `(s*)`.
- **`./`:** the import matcher takes a leading `./` off, and the reading takes `.` for a level.
- **`(.)[q]`:** a class of one character is read as that character escaped, so the name looked for is `(.)q`.
- **`or(…)`, `inFolder(…)`:** the finding of a glob that can never match is made where nothing of the selection is live
  (`Ground::is_dead`, `native/crates/eess-ts-native/src/vacuity.rs`), and the reading is asked only there.

## Fix

Not built; the direction only. For braces, each alternative is a glob of its own and can be asked by itself. A leading `./` is
taken off before the glob is read. A class of one letter is tried as its text too. In a selection, each glob that matches nothing
is asked, whatever the others match. `(s*)`, a wildcard inside a name that needs escaping, has no literal reading; it may stay a
limit the guide states.

## Verification

- [ ] Red test written first, through `rule.violations()`: `notImportFrom('src/app/{(staff),(admin)}/**')` over a module that imports a file of `src/app/(staff)` does not pass; red today.
- [ ] The same for `'./src/app/(staff)/**'` and for a folder `(.)[q]`.
- [ ] `or(…)` and `inFolder(…)` with one live glob and one that misreads a folder's name do not pass in silence.
- [ ] The escaped form each finding names finds the import, and a group that is meant (`src/{core,probe}/**`) is left alone.
- [ ] `docs/core-concepts.md`, "A folder whose name holds glob characters", says only what is still true.
