# Bug 1131: an import glob written with an alias still passes over a folder whose name it misreads

## Status

- **State:** Draft. Reproduced on `@nielspeter/eess-ts` 1.0.7 as released (from npm, TypeScript 5.9.3, Node 24) and on the branch that fixes [bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md), which does not reach it. No red test written.
- **Severity:** High — **false green**, in released code, and the same one as [bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md): the rule examines the module, finds nothing, and the module imports a file of the folder. `@/…` is how a new Next.js project writes its own imports, so an author who copies the import's text into the rule writes this glob.
- **Origin:** review · reading the fix of [bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md) before its pull request, 2026-12-28
- **Reported:** 2026-12-28

## Symptom

`tsconfig.json` maps `"@/*"` to `"./src/*"`, and `src/app/(shop)/home/page.tsx` holds
`import StaffLayout from "@/app/(staff)/layout"`. Rules over that one file:

| the condition                                   | 1.0.7                   | with that fix              |
| ----------------------------------------------- | ----------------------- | -------------------------- |
| `notImportFrom('src/app/(staff)/**')`           | examined 1, found 0     | the misread glob's finding |
| `notImportFrom('@/app/(staff)/**')`             | **examined 1, found 0** | **examined 1, found 0**    |
| `notImportFrom('@/app/\\(staff\\)/**')`         | examined 1, found 1     | examined 1, found 1        |
| `notImportFrom('src/app/{(staff),(admin)}/**')` | **examined 1, found 0** | **examined 1, found 0**    |
| `notImportFrom('src/app/(s*)/**')`              | **examined 1, found 0** | **examined 1, found 0**    |

The project of [bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md)'s
Reproduction shows it, with these globs in place of its list.

## Root cause

An import's target is matched by the specifier as it is written too, unless that is a path
(`Context::target`, `native/crates/eess-ts-native/src/eval.rs:1949`): that is why the escaped alias finds the import.
[Bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md)'s check (`Ground::misread`, `native/crates/eess-ts-native/src/vacuity.rs`) asks what exists of the project's
files and of the disk, and no file is called `@/app/(staff)/layout`.

The last two rows have another reason: a level is read as text whole or as a pattern whole
(`native/crates/eess-ts-native/src/misread.rs`), and no folder is called `{(staff),(admin)}` or `(s*)`.

## Fix

Not built; the direction only.

- **The alias:** the same reading, asked of the specifiers the project's modules import as well as of its paths: a
  specifier that the glob names when read as text, and does not match as written, is the same finding, and says "which
  this project imports" where it says "which exists".
- **A level that is a pattern over such names:** for braces, each alternative is a glob of its own, and can be read by
  itself. `(s*)`, a wildcard inside a name that needs escaping, has no literal reading; whether it can be told from a
  group that is meant is to be decided, and it may stay a limit the guide states.

## Verification

- [ ] Red test written first, through `rule.violations()`: `notImportFrom('@/app/(staff)/**')` over a module that imports `@/app/(staff)/layout` does not pass; red today.
- [ ] The escaped form it names finds the import, in the same test; an alias over a folder no module imports still passes.
- [ ] `'src/app/{(staff),(admin)}/**'` does not pass over `(staff)`; red today.
- [ ] `docs/core-concepts.md`, "A folder whose name holds glob characters", no longer says that an alias is not checked.
