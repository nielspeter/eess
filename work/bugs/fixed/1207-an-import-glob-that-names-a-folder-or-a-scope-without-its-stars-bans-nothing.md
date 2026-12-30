# Bug 1207: an import glob that names a folder or a scope, without `/**`, bans nothing

## Status

- **State:** Fixed — 2026-12-30, on `a-ban-that-cannot-bite`: a rule that passes because of such a glob says so, and says what to write.
- **Severity:** High. **A false green**, in released code. `notImportFrom('src/infra')` over a project that has the folder `src/infra` examines the module, finds nothing and passes while the module imports from that folder. It is no slip of the hand: `resideInFolder('src/infra')`, in the same rule, takes the folder written so. A real project has the second form, a scope alone, in one call of eight.
- **Origin:** self-found · the comparison of eess-ts and eess-py, and a count of 175 globs in the rules of four projects, 2026-12-30 ([spike 1206](../../spikes/1206-a-target-that-names-nothing.md))
- **Reported:** 2026-12-30 · **Fixed:** 2026-12-30

## Symptom

As it was in 1.3.0. `src/app/order.ts` has `import { db } from '../infra/db.js'`, and `src/infra/db.ts` is there. A module of `src/pkg` imports `@nielspeter/eess-ts`:

| the rule                                                                                            | the answer                             |
| --------------------------------------------------------------------------------------------------- | -------------------------------------- |
| `notImportFrom('src/infra/**')`, `('src/infra/*')`                                                  | examined 1, found 1                    |
| `notImportFrom('src/infra')`, `('src/infra/')`, `('**/infra')`, `('**/infra/')`, `('**/src/infra')` | **examined 1, found 0**                |
| `notImportFrom('src/legacy/**', 'src/infra')`                                                       | **examined 1, found 0**                |
| `onlyHaveTypeImportsFrom('src/infra')`                                                              | **examined 1, found 0**                |
| `onlyImportFrom('src/infra')`                                                                       | examined 1, found 1: red, the safe way |
| `notImportFrom('@nielspeter/**')`, `('@nielspeter/*')`                                              | examined 1, found 1                    |
| `notImportFrom('@nielspeter')`, `('@nielspeter/')`, `('**/@nielspeter')`                            | **examined 1, found 0**                |

`eess-ts check` exits 0, and `eess-ts doctor` names neither.

eess-py says it, and says what to write: `not_import(files("app"))` fails with "this rule's target files("app") names no file: it names a folder, and a glob matches files: write 'app/\*\*'" (eess-py 1.1.2). `strictBoundaries()` says it of its own `shared` option.

## Root cause

An import is asked by the file that it leads to and by its text, and a folder is neither. The finding of [bug 1118](./1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md) asks the project and one place on disk what a condition's glob names, but only where a level of the glob can be misread. A plain folder's name cannot be, so it is not asked. A scope is no module: no import is written `from '@nielspeter'`.

**Where a folder's name does find an import.** Under a `baseUrl` or an alias, `import { db } from 'src/infra'` has the text `src/infra`, and `notImportFrom('src/infra')` finds it. So does `'**/infra'` with `from '@/infra'`. The same rules pass over `from 'src/infra/db'`. So a folder's name is not wrong by itself: it is wrong where no import of the project is written so.

## Fix

**What such a glob matches is as it was. A rule that passes because of it has a configuration finding**, one for each glob, which names the folder and says what to write, in the words of eess-py. No comment and no baseline takes it away ([ADR-009](../../../adr/009-agent-first-failure-surfaces.md)). It is decided by facts:

- **a folder's own path**: the glob's last name has no wildcard in it, it is met by a folder that is there, and no file has it. The folders are those of the project's files, those that its imports lead into, and the one place on disk that a glob without a wildcard names (`tools/gen`, outside `include`);
- **a scope alone**: `@name`, `@name/` or `**/@name`, by the text.

**Asked are the steps that pass when their glob finds nothing:** `notImportFrom()`, `notImportFromWithOptions()`, `onlyHaveTypeImportsFrom()` and what is built on them (`mustNotDependOn()`, `typeOnlyFrom()`, the `restrictedPackages` of `layeredArchitecture()`); a `'!…'` in `onlyImportFrom()`, which then takes nothing out of what is allowed; and `importFrom()` in `.that()`, which then selects no module.

**Not asked:**

- `onlyImportFrom('src/infra')`, `dependOn('src/infra')` and `onlyBeImportedVia('src/infra')` are red already;
- `.that().notImportFrom('src/infra')`, and `not(importFrom('src/infra'))`, leave no module out, so the rule asks more than was meant and not less. What a rule leaves out is a question of [spike 1206](../../spikes/1206-a-target-that-names-nothing.md);
- a query (`.violations()` of a selection with no condition), which no rule hangs on.

**Nothing is said where the glob is right as it is**, for a run that is rightly green has to stay green:

- it finds an import of the project;
- an import may be written that it finds. `from 'src/infra'` is one under a `baseUrl` where the folder has an index, and `'**/infra'` finds `from '@/infra'`: the names that `paths` and `baseUrl` give the folder are put to the resolver;
- a package of that name is installed (`'**/graphql'` beside a folder `graphql`), read from the `node_modules` between the tsconfig and the repository's root;
- another glob of the same step finds what is in the folder, or a package of the scope: `notImportFrom('@acme', '@acme/**')`;
- it is one name with no `/`. `'infra'` is a package's name.

**Known limits.**

- `'**/gen'` for a folder that no project file is in and no import leads into is not told: the disk is not walked for it, as it is not in [bug 1118](./1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md), for what a walk gives up on would decide the rule ([ADR-016](../../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)).
- `'./'` and `'../infra'` are not asked: dots alone are [bug 1194](../1194-an-import-glob-of-dots-alone-is-silent.md), and a glob that goes up is asked by the text ([bug 1181](./1181-an-import-glob-that-starts-with-a-dot-and-has-a-star-matches-no-import-as-written.md)).
- The `restrictedPackages` of `layeredArchitecture()` make a rule of each package, so `['@acme', '@acme/**']` there is told of the first, though the second is right beside it. The first does nothing and can go.
- `'**/internal'`, meant for a part of a package (`from 'kit/internal'`) in a project with a folder of that name and no such import yet, is told. The package's name is the way out: `'kit/internal'`.
- A package that is known to a lock file alone and is in no `node_modules` (Yarn's Plug'n'Play) is not seen as installed.
- A folder that is **not** there is another question, which [spike 1206](../../spikes/1206-a-target-that-names-nothing.md) answers. Its kin among rules of absence is [bug 1042](../1042-a-glob-whose-text-can-never-match-passes-a-rule-of-absence.md).

The code is `native/crates/eess-ts-native/src/eval/bare_folder.rs`.

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/an-import-glob-that-names-a-folder-is-told.test.ts`, 22 of its 30 cases red on 1.3.0's engine; `check()` and `eess-ts check` with it. The glob each finding says to write finds the import that passed.
- [x] The crate's own tests, over a project held in memory and one on disk: `native/crates/eess-ts-native/src/eval/bare_folder/tests.rs`. Each branch that decides was sabotaged by itself, 45 in all, and each turned a test red.
- [x] The rules of three real projects and of this repository, 1,252 requests as their own runs sent them, put to the released engine and to this one. 107 hold a step that is asked here, and 83 of these could be judged again. **One turns red, rightly:** a scope alone in a list of eight packages, which had banned nothing. The other 24 run over a folder that a test makes and removes; none of their globs is a folder or a scope alone, and several are written as a pair (`'x'`, `'x/**'`), which is why a pair is quiet.
- [x] No recorded answer changed.

Deferred: none
