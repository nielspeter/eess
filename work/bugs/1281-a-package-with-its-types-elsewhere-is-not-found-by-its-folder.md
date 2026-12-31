# Bug 1281: a package whose types lie elsewhere, or that has none, is not found by its folder in `node_modules`

## Status

- **State:** Draft. Measured in a time-boxed spike, below; the fix waits for a decision. No red test is written.
- **Severity:** High. A false green in released code, for a rule that this repository's documentation gives as its example.
- **Origin:** [bug 1196](./1196-three-imports-whose-path-is-not-the-file-that-is-named.md), its larger half
- **Reported:** 2026-12-30; given a record of its own 2026-12-31

## Symptom

`notImportFrom('**/node_modules/express/**')` passes over `import express from 'express'`, where the types of `express` lie in `@types/express`. `docs/modules.md` and `docs/slices.md` both teach that rule. Measured on eess-ts 1.5.0 as it is to be released (the three first rows of the first glob on 1.3.0 too), under `bundler` and `node16`, in npm's flat layout, hoisted, split over two `node_modules`, and pnpm's:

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

**Proposed, for a decision: e.** An import of a package has the name `node_modules/<package>/<the rest>` besides its path and its name as written:

1. Where its path lies in a `node_modules`, that is what follows the last one, with `@types/` taken off and `scope__name` read as `@scope/name`. pnpm's store, a hoisted package and a second `node_modules` all give the same name.
2. Where TypeScript gives it no declaration and the package is installed, it is `node_modules/` and the import as written. Installed: its folder is found as Node finds it, from the importing file upward, and really lies in a `node_modules`.
3. It is asked only of a glob that names the folder `node_modules`, as the second name of a module of Node's own is asked only of a glob that names a module ([bug 1279](./fixed/1279-a-ban-on-the-folder-events-is-red-for-node-events.md)). None of the broad rules needs it. A glob for a folder does: without it a ban on `'*/lib/**'` would find an import of a package named `lib`, and `'*/*'` each one with no types.
4. A message names the import as the file writes it.

What stays without it, and is written in `docs/modules.md` with the bare name as the answer: a package that is not installed; a workspace's own package, which is the project's source, so that `'**/node_modules/**'` in a list does not let in 2,874 imports of it; and a name that `paths` leads to the JavaScript file of a package.

**What an adopter does.** Nothing for a rule that is right. A ban that turns red names an import that it forbids. A list with `'**/node_modules/**'` needs no extra name for a package with no types. The changeset says both, as those of [bug 1207](./fixed/1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md) and [bug 1240](./fixed/1240-a-ban-on-fs-passes-node-fs-and-the-other-way.md) did.

`eess-ts doctor` is then right about each installed package. It needs one change: it calls `'**/node_modules/@own/core/**'` "met by a package" too, by the link of a workspace's own package, and the rule finds none. There it has to say that nothing meets the glob, and offer `'@own/core'`.

## Verification

- [ ] Red test written first, through the public door: the table of the symptom, in its layouts.
- [ ] `'**/lib/**'`, `'*/*'` and `'**/events/**'` find no import by the added name.
- [ ] A stylesheet of a workspace's own package is no package.
- [ ] The example in `docs/modules.md` and `docs/slices.md` finds an import of `express`.
- [ ] `doctor` and `check` agree on each row of the table, a workspace's own package among them.

Deferred: none
