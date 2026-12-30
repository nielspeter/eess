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

**What such a glob matches is as it was. A rule that passes because of it has a configuration finding**, one for each glob, which names the folder and says what to write, in the words of eess-py. No comment and no baseline takes it away ([ADR-009](../../../adr/009-agent-first-failure-surfaces.md)).

**It is said only where nobody can have meant the glob as it is**, for a run that is rightly green has to stay green in a 1.x. Two forms are asked:

- **a folder's own path from the project's folder**: `src/infra`, `src/infra/`, `./src/infra`, `src/{infra,app}`. Its first and its last name are written in letters, a folder that is there meets it, and no file does. The folders are those of the project's files, those that its imports lead into, and the one place on disk that a glob without a wildcard names (`tools/gen`, outside `include`);
- **a scope alone**: `@name` or `@name/`.

**Asked are the steps that pass when their glob finds nothing:** `notImportFrom()`, `notImportFromWithOptions()`, `onlyHaveTypeImportsFrom()`, `mustNotDependOn()` and `typeOnlyFrom()`; a `'!…'` in `onlyImportFrom()`; and `importFrom()` in `.that()`, which then selects no module.

**Quiet, for an import may be written that the glob finds:**

- `'**/infra'`, and each glob that starts with a pattern. It finds nothing in `src/infra`, and it does find `from '@acme/kit/infra'`; `'**/events'` finds `from 'events'`, and `'**/dist'` finds `from 'kit/dist'`;
- a path that starts as one of Node's own modules does (`stream/web`), or as a package that a file of the project may import, one in a `node_modules` or a `package.json` beside or above it (`electron/main`, `firebase/functions`);
- a path or a scope that a key of `paths` takes (`"@*"`, `"src/*"`), that a `declare module` names (`'@env'`), or that leads to a file from `baseUrl`;
- a glob that finds an import of the project now.

**Quiet too: a thing said twice.** `notImportFrom('@acme', '@acme/**')` is right as it is, and so is the pair in two steps with `.andShould()`, in the two halves of an `or()`, and in the `restrictedPackages` of `layeredArchitecture()`. That preset makes a rule of each package, and one rule does not know what the next one says, so nothing is asked of it.

**And a folder beside its own index**, `notImportFrom('src/infra', 'src/infra/index.ts')`: the index may be all that is forbidden, with an import of what is behind it allowed, and `'src/infra/**'` would forbid that too.

**What to write has been tried.** A glob is offered only where the step, with it, finds a file of the folder. For `/src/infra`, `src//infra` and `src/./infra` the same glob with `/**` finds nothing, and the finding says `src/infra/**`. For `onlyImportFrom('src/**', '!src/infra')` there is no such glob: a `'!…'` beside another takes nothing out, with `/**` or without ([bug 1260](./1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md)). The finding says so, and gives two steps to write, the second of them `.notImportFrom("src/infra/**")`.

**Not asked:**

- `onlyImportFrom('src/infra')`, `dependOn('src/infra')` and `onlyBeImportedVia('src/infra')` are red already;
- `.that().notImportFrom('src/infra')`, and `not(importFrom('src/infra'))`, leave no module out, so the rule asks more than was meant and not less. What a rule leaves out is a question of [spike 1206](../../spikes/1206-a-target-that-names-nothing.md);
- a query (`.violations()` of a selection with no condition), which no rule hangs on.

**Still silent.** Each of these finds nothing of what it was written for, and is as it was in 1.3.0. A 2.0 can ask them, as it can ask a folder that is not there ([spike 1206](../../spikes/1206-a-target-that-names-nothing.md)):

- `'**/infra'` beside a folder `src/infra`, and `'**/@acme'`;
- `'infra'` beside a folder `infra` at the project's root: it is a package's name;
- a set that is a folder's name: `'src/inf*'`, `'src/@(infra|legacy)'`, `'@ac*'`, `'@{acme,b}'`;
- a scope alone in `restrictedPackages`;
- a path whose first folder has the name of a module of Node's: `'domain/entities'`, `'process/steps'`;
- a path that a key of `paths` takes and that leads to no file through it: `'src/infra'` under `"src/*"`, where the folder has no index.

**Known limits the other way.** A path of a package that no `package.json` and no `node_modules` has, where a folder of the project has the same path, is told. An alias that only a bundler knows, `'@components'`, is read as a scope; what the finding says to write, `'@components/**'`, is what finds its imports.

`'./'` and `'../infra'` are not asked: dots alone are [bug 1194](../1194-an-import-glob-of-dots-alone-is-silent.md), and a glob that goes up is asked by the text ([bug 1181](./1181-an-import-glob-that-starts-with-a-dot-and-has-a-star-matches-no-import-as-written.md)). For a project held in memory the disk is not asked for the folder.

The code is `native/crates/eess-ts-native/src/eval/bare_folder.rs`.

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/an-import-glob-that-names-a-folder-is-told.test.ts`, 22 of the 30 cases that it had at first were red on 1.3.0's engine; `check()` and `eess-ts check` with it.
- [x] **Narrowed after a review** that ran 217 rules on 1.3.0 and on this, and once more after its second look. The first version told `'**/events'` and `'**/dist'`, which are live bans, offered globs that find nothing, and told a pair that says a thing twice; the second told a folder beside its index, and a package that is in `package.json` and not installed. Its cases are tests now.
- [x] Each form that is told, with the glob it says to write put in the place of the one that is there, over an import of what is in the folder: `native/crates/eess-ts-native/src/eval/bare_folder/tests.rs`, and through the public door for the first form. So is the step it says to add for the one form that no glob mends.
- [x] Each branch that decides, broken by itself: 65, each red. Nine were green at first: three of them decided nothing and are gone, and six have a test now.
- [x] The rules of three real projects and of this repository, 1,252 requests, put to 1.3.0's engine and to this one: **one rule turns red, and rightly**. It forbids eight packages, and one of the eight is a scope alone. 24 of the 107 rules that hold a step this asks could not be judged again, since a test makes their folder and takes it away; their globs were read by eye.
- [x] No recorded answer changed.

Deferred: none
