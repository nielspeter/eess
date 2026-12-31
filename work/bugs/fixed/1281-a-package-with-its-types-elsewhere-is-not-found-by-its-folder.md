# Bug 1281: a package whose types lie elsewhere, or that has none, is not found by its folder in `node_modules`

## Status

- **State:** Fixed — 2026-12-31, on `a-package-by-its-folder`: an import of an installed package has one more name, by the package's folder, that a glob with `node_modules` in it is asked of.
- **Severity:** High. A false green in released code, for a rule that this repository's documentation gives as its example.
- **Origin:** [bug 1196](../1196-three-imports-whose-path-is-not-the-file-that-is-named.md), its larger half
- **Reported:** 2026-12-30; given a record of its own 2026-12-31 · **Fixed:** 2026-12-31

## Symptom

`notImportFrom('**/node_modules/express/**')` passes over `import express from 'express'`, where the types of `express` lie in `@types/express`. `docs/modules.md` and `docs/slices.md` both teach that rule. Measured on eess-ts 1.5.0 (the three first rows of the first glob on 1.3.0 too), under `bundler` and `node16`, in npm's flat layout, hoisted, split over two `node_modules`, and pnpm's:

| the import                                              | its path today                    | `'**/node_modules/<name>/**'` | `'node_modules/<name>/**'`                                    |
| ------------------------------------------------------- | --------------------------------- | ----------------------------- | ------------------------------------------------------------- |
| of a package with types of its own                      | `node_modules/zod/index.d.cts`    | found                         | found only in the project's own `node_modules` as npm lays it |
| with its types in `@types`, `@types/scope__name` too    | `node_modules/@types/express/…`   | **not found**                 | **not found**                                                 |
| with no types, or of a part that `@types` does not have | none                              | **not found**                 | **not found**                                                 |
| of a package that is not installed                      | none                              | not found                     | not found                                                     |
| of a workspace's own package, by its link               | its source, `packages/core/src/…` | not found                     | not found                                                     |

The bare name, `notImportFrom('express', 'express/**')`, finds each of them in each layout.

- `onlyImportFrom('src/**', '**/node_modules/**')` is **red** over an import of a package with no types, which it means to let in.
- `eess-ts doctor` counts both blind globs as "met by a package", for it looks for the folder on disk. It says that the ban is alive, and the ban finds nothing.
- Two rules of a real project ban a dropped package so. It has no types of its own, so they will pass on the day that somebody installs it again.

## Root cause

An import is known by the file that TypeScript reads for it, and by its name as written. For `express` that file is the declaration in `@types`. For a package with no types TypeScript's resolver gives a JavaScript file, and eess-ts keeps no path (`takes`, `native/crates/eess-ts-native/src/project.rs`). Neither path has `node_modules/express` in it, and the name as written has no `node_modules`.

## The spike

Run 2026-12-31 on `eess-py-next` at 32d79ea22, whose engine is that of eess-ts 1.5.0. A build of the engine that is not kept gave an import one more name, by a switch, and each choice was asked of the same projects.

**What is there.** 33 configurations of five real projects, this one among them, import a package 5,644 times: 5,076 times one with types of its own, 541 times one with its types in `@types` (526 of them `react`), 7 times one that has types alone, and 20 times one with no types that is installed (some are stylesheets). 55 imports are of a package that is not installed. Beside them, 2,874 are of a workspace's own packages behind a link.

**A ban by its folder for each package that a configuration names** (382), beside the ban by its bare name. A blind ban finds fewer imports than the bare one does:

| the name that an import of a package has besides                                        | blind `'**/node_modules/<name>/**'` of 29 | blind `'node_modules/<name>/**'` of 271 | what else it does                                                                                                              |
| --------------------------------------------------------------------------------------- | ----------------------------------------- | --------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| a. none: the documentation teaches the bare name                                        | 29                                        | 271                                     | every such rule that is written already stays blind                                                                            |
| b. its declaration's path with `@types/` taken off                                      | 14                                        | 256                                     |                                                                                                                                |
| c. b, and `node_modules/<as written>` for an installed package with no types            | 0                                         | 244                                     | `onlyImportFrom('**/node_modules/**')` lets in the 20 imports of such a package                                                |
| d. c, and that name for every bare import                                               | 0                                         | 244                                     | the same list lets in 54 more, which lead to nothing: a broken alias passes                                                    |
| e. c, and for a package with types of its own too: `node_modules/<name>/…` for them all | 0                                         | 0                                       | the same as c                                                                                                                  |
| f. the path of its JavaScript file                                                      | not built                                 | not built                               | three of 18 packages lie in a `lib` of their own: a ban on a project's folder, `'**/lib/**'`, would find an import of `qrcode` |

The 271 are a second hole that the spike found: `node_modules` lies at the repository's root or in pnpm's store, and a glob with no `**/` before it is read from the project's own folder.

**Over broad rules made from the names of the 33 configurations** (34,247 rules, 5,857 with `node_modules` in the glob), with d and e together, the widest of them:

- Not one of the 28,390 rules whose glob does not name `node_modules` changes, even where the added name is asked of every glob.
- 30 bans by `'**/node_modules/<name>/**'` turn from green to red, in 14 configurations. The bare name finds each of these imports too.
- 221 bans by `'node_modules/<name>/**'` turn from green to red, in all 33.
- No `onlyImportFrom()` turns wholly green. `'**/node_modules/**'` says 74 findings fewer in 9 configurations, and 20 fewer in 7 with c or e.
- `onlyImportFrom('!**/node_modules/<name>/**')` changes as the ban does, and `dependOn('**/node_modules/express/**')` no longer reports a module that imports `express`.
- `'**/node_modules/@types/**'` finds what it found.

**Over the real rules** of the same projects: 6,037 runs of 412 rules in six projects, with the same widest name. None differs. One rule of this repository and eleven of another project name a package by its folder, and none of them passes over an import today.

**The time**, the median of five fresh processes in turn: 380 ms and 398 ms for the first rule over 948 files, 125 ms and 121 ms, 51 ms and 50 ms over two others. Each further rule takes 4 to 18 ms with the name and without it. The differences are smaller than those between two runs of one build.

**The shape of a trap.** The spike's build took a stylesheet of a workspace's own package, `@own/ui/styles.css`, for an installed package with no types, for its link lies in `node_modules`. Two imports in two configurations. The package's real folder tells them apart.

## Fix

**Decided 2026-12-31: e.** With c a reader could not know why `'node_modules/express/**'` finds an import and `'node_modules/zod/**'` does not. Not d: an import that leads to nothing would be a package by its name, and a broken alias would pass a list that lets packages in.

An import of an installed package has the name `node_modules/<package>/<the rest>` besides its path and its name as written (`native/crates/eess-ts-native/src/package_names.rs`):

1. Where its path lies in a `node_modules`, that is what follows the last one, with `@types/` taken off and `scope__name` read as `@scope/name`. pnpm's store, a hoisted package and a second `node_modules` all give the same name.
2. Where TypeScript gives it no file and the package is installed, it is the import as written, without a mark as in `untyped?worker`; for the package as a whole it is the folder, `node_modules/untyped/`, so that `'**/node_modules/*/**'` holds for it too.
3. Installed is what Node finds, from the importing file upward, and what really lies in a `node_modules` (`native/crates/eess-ts-native/src/project/installed.rs`). A link that leads outside every `node_modules`, a workspace's own package, is the project's source, with its stylesheet too. So is the name of the package that the file is in, where its `package.json` has `exports`: Node reads those and looks in no `node_modules`, though a published copy of the package lies there. The first draft took it for the copy, and a recorded case (`own-name-cached-answer-not-taken`) showed that.
4. It is asked only of a glob that has `node_modules` as the whole name of a folder, in letters. In braces, each glob that they make is asked by itself, by the kernel's own reading of them, `globs_of_braces()` ([bug 1225](./1225-a-glob-that-begins-with-a-brace-is-read-as-a-path-from-the-project-whatever-is-in-it.md)). There is no second one here.
5. A finding that another name gives is told by that name, in the words it had, so a baseline keeps its entries. The first draft did not: it told a finding of `'node_modules/zod/**'` as `imports "zod"`, where it was `imports "node_modules/zod/index.d.ts"`. A finding by the new name alone names the import as the file writes it.

**`doctor`** calls such a glob "met by a package" where the package is installed, by the same test. A workspace's own package by its folder is a finding, with the glob to write: `'@own/core/**'`. Where the rule forbids that too, this glob can go, as [bug 1278](./1278-doctor-offers-the-glob-that-the-same-call-already-has.md) has it for a folder. For a package that is not installed the ground is `not-asked` as before, and the exit code too, for a ban on a package is never dead. The glob that does find an import of it is in the entry as `write`, and listed at the end.

**The documentation** teaches the name, `'express/**'`, and has a section on what the folder form finds and what it does not.

### The proof that a `!…` takes nothing out

`onlyImportFrom()` tells that a `!…` takes nothing out where another of its globs has all that the `!…` names ([bug 1260](./1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md), `native/crates/eess-ts-native/src/eval/allows_all.rs`). It rests on this: each name of an import that the glob in the `!…` holds for, the other holds for. The new name keeps it, and that file is not changed:

- If the glob in the `!…` holds for the new name, it has `node_modules` in letters, and that is the first folder of the name. So all that stands before it in the glob is `**`.
- The other glob is a beginning of that one, with `/**`. Either it has the `node_modules` too, is asked of the same name, and holds for it. Or it is `**` alone, which holds for every import.
- Both need that the name has `node_modules` once, at its beginning, and that a glob has to name it in letters. Four such lists are in the test, over imports of a package with no types: nothing is found, and that is told.

`dependOn()` and the selections by `notImportFrom()` tell it of the same proof ([bug 1223](./1223-depend-on-and-a-selection-by-not-import-from-read-a-negated-glob-beside-another-as-everything-else.md)) and ask the same of each import, so it holds there too. A file that imports, of `onlyBeImportedVia()`, is not asked of this name.

### What an adopter does

Nothing for a rule that is right. A ban that turns red names an import that it forbids. A list with `'**/node_modules/**'` needs no extra name for a package with no types.

### What stays

The name of the package finds each of these, and `docs/modules.md` says so:

- a package that is not installed;
- a workspace's own package;
- a name that `paths` leads to a package's JavaScript file, or to types that the project wrote itself: TypeScript gives the first no file and the second a file of the project. `doctor` does not know of it, and says "met by a package";
- a package with neither types nor a `package.json`, which no package manager makes;
- a glob with a folder before `node_modules`, `'packages/app/node_modules/zod/**'`, or an absolute one. It is asked of the path alone, as it was.

## Measured, the fix itself

The same projects, twice: eess-ts 1.5.0 beside the fix; and the fix as it goes in beside the commit that it stands on, the branch of [bug 1225](./1225-a-glob-that-begins-with-a-brace-is-read-as-a-path-from-the-project-whatever-is-in-it.md), both packed and installed. The rule for the name of the file's own package, above, is in the second pair alone. Where nothing else is said, the two pairs gave the same figures.

- **The real rules**: 6,037 runs of 412 rules in six projects. None differs, not one finding came or went.
- **A ban by its folder for each package that a configuration names** (382 of them, 33 configurations): of `'**/node_modules/<name>/**'` 29 were blind, over 529 imports, and none is now. Of `'node_modules/<name>/**'` 271 were, over 4,558 imports, and none is now. The bans on a workspace's own package (41, over 2,876 imports) find by the folder what they found: nothing. So do those on the seven names that lead to no installed package (282 imports, most of them by an alias of the project's own).
- **Lists.** `onlyImportFrom('**/node_modules/**')` and `onlyImportFrom('src/**', '**/node_modules/**')` say 18 findings fewer in 7 configurations, each an import of an installed package with no types. `notImportFrom('**/node_modules/**')` says the same 18 more. `onlyImportFrom('node_modules/**')` says 4,110 fewer in 32. `'**/node_modules/@types/**'` finds what it found. None of these turns wholly green, and none that was green turns red.
- **40,476 broad rules** over the 33 configurations, of the first pair, each finding compared with its text. Not one of the 34,068 whose glob does not name `node_modules` differs. Of the 6,408 that name it 633 do: 26 bans by `'**/node_modules/<name>/**'` turn from green to red in 13 configurations, and 217 by `'node_modules/<name>/**'` in 32. No `onlyImportFrom()` turns green, and `dependOn()` over a package's folder says 480 findings fewer in 13, each of a module that does import the package. Of the second pair, 25,176 such rules over 27 of the configurations: none of the 21,798 whose glob does not name `node_modules` differs, and none turns green.
- **The time**, of the first pair, the median of five fresh processes in turn, while other builds ran: 580 and 492 ms for the first rule over 948 files, 321 and 317 ms, 132 and 127 ms over two others, the first of each pair without the fix. A further rule that names `node_modules` takes 19 and 20 ms, 12 and 12, 12 and 13. The differences are smaller than those between two runs of one build.

## Verification

- [x] Red test first, through the public door: `packages/ts/tests/a-package-is-found-by-its-folder.test.ts`. 95 of its first 172 were red: each row of the table in five layouts, with and without `**/`, for `notImportFrom()`, `onlyImportFrom()`, the `!…`, `onlyHaveTypeImportsFrom()`, `dependOn()` and the two selections. The other 77 say what is to stay.
- [x] `'**/lib/**'`, `'*/lib/**'`, `'*/*'` and `'{**/node_modules/absent/**,*/*}'` find what eess-ts 1.5.0 finds.
- [x] A stylesheet of a workspace's own package is no package.
- [x] `'**/node_modules/<package>/**'`, which the documentation gave as its example, finds an import of a package with its types in `@types`, as `express` has them.
- [x] `doctor` and `check` agree on a workspace's own package, on one half of braces that is dead, and on a package that is not installed; what `doctor` says to write finds the import (`packages/ts/tests/doctor-names-a-dead-target.test.ts`).
- [x] A project of the caller's own ts-morph, over the disk and in memory.
- [x] A package that imports itself by its name, with a published copy beside it.
- [x] The recorded cases of the loader: 11 of 467 comparisons differ by this change. They have 16 findings more between them, and none fewer. Each is an import of a package that is installed above the file and that TypeScript gives no file; they were read one by one, and are pinned under this record in `native/conformance/cases/ts-loader/decided.json`.

Deferred: none
