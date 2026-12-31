# Bug 1222: a `!` glob beside another in `onlyBeImportedVia()` lets in what it names

## Status

- **State:** Fixed — 2026-12-30, on `a-negated-glob-in-only-be-imported-via-is-told`: a rule that can find nothing for such a glob fails, and says which steps to write.
- **Severity:** High. **A false green**, in released code, for a list that reads as a real rule: `onlyBeImportedVia('src/**', '!src/old/**')` reads as "from `src`, but not from `src/old`", and an import by a file of `src/old` passes.
- **Origin:** self-found, building [bug 1260](./1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md), which is the same defect in `onlyImportFrom()`
- **Reported:** 2026-12-30 · **Fixed:** 2026-12-30

## Symptom

As it was in 1.4.0. `src/infra/db.ts` is imported by `src/app/order.ts` and by `src/old/o.ts`:

| the rule about `src/infra/db.ts`                   | the answer  |
| -------------------------------------------------- | ----------- |
| `onlyBeImportedVia('!src/old/**')`                 | found 1     |
| `onlyBeImportedVia('src/app/**')`                  | found 1     |
| `onlyBeImportedVia('src/**', '!src/old/**')`       | **found 0** |
| `onlyBeImportedVia('!src/old/**', '!src/gone/**')` | **found 0** |

**What to write today**, two steps, each with one of the globs, tried on eess-ts 1.4.0: `.onlyBeImportedVia('src/**').andShould().onlyBeImportedVia('!src/old/**')`.

## Root cause

A module that imports is allowed where any one of the globs matches its path, and `!src/old/**` matches every path that is not in `src/old`. So a second glob can only allow more (`native/crates/eess-ts-native/src/eval/judge.rs`, `judge_importers`).

## Fix

**What a glob matches is as it was. An `onlyBeImportedVia()` that can find nothing because of a `!` has the configuration finding of [bug 1260](./1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md)**, one for each step, by the same proof and nowhere else:

```text
A glob of this rule's importer condition takes nothing out: an importer is allowed where any one of the step's globs allows it.
Each importer that "!src/old/**" names is allowed by "src/**", and it allows every other, so the step can find none. Write two
steps: .onlyBeImportedVia("src/**").andShould().onlyBeImportedVia("!src/old/**").
```

- **It is told where another glob covers a `!`**, `'src/**', '!src/old/**'`, or `'**', '!src/old/**'`. No star matches a name with a dot before it where the path of a file is asked, so `'src/**', '!src/.gen/**'`, which finds an importer in `src/.gen`, is not told. Nor is an absolute `!` under `'**'` where the project itself is in such a folder.
- **What to write** has a step for each `!`, for no step forbids an importer. A folder's own path is written with its `/**`: no path of a file matches it alone, and the step would let everything in ([bug 1224](./1224-only-be-imported-via-of-a-folder-with-no-stars-lets-every-importer-in.md)). Where the list has a glob besides the one that covers, the finding says how to keep an exception: `.onlyBeImportedVia("!src/old/**", "<the exception>")`.

**Known limits** are those of [bug 1260](./1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md), as silent as before: `'!src/old/**', '!src/app/**'` lets everyone in, `'src/app/**', '!src/old/**'` finds an importer in `src/old` and none from anywhere else, `'src/**', '!**/*.test.ts'` finds a test outside `src`. Only a glob that is known is read, as there, by the same function: `'**', '!**/*.{test,spec}.ts'` finds nothing, and is not told. `'!**/*.test.ts'` is, since [bug 1227](./1227-a-negated-glob-with-a-star-beside-letters-is-not-told-of-under-another.md).

**No preset has the condition**, so there is no preset's option to speak of: `layeredArchitecture()`, `strictBoundaries()`, `dataLayerIsolation()`, `agentGuardrails()` and the recommended rules build none.

**Left for a 2.0**, with [bug 1260](./1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md): to read the list as people read it.

**Asked of every other word of eess-ts that takes several globs**, by reading and then on 1.4.0:

| the word                                                                 | a `!` beside another glob                                                                                                                                 |
| ------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `dependOn()`, and `.that().notImportFrom()`                              | **silent** in 1.4.0, told since: [bug 1223](./1223-depend-on-and-a-selection-by-not-import-from-read-a-negated-glob-beside-another-as-everything-else.md) |
| the condition `notImportFrom()`, `onlyHaveTypeImportsFrom()`             | forbids more than is meant, so it is red                                                                                                                  |
| `.that().importFrom()`                                                   | selects more than is meant, so more is judged                                                                                                             |
| the smells' `ignorePaths()`, `ruleFiles` of `agentGuardrails()`          | leaves out every file where the `!` is a part of the other glob, and the rule says that it examined none                                                  |
| the smells' `inFolder()`, called twice                                   | looks in more folders than is meant                                                                                                                       |
| `resideInFile()`, `resideInFolder()`, a slice, a layer, `folders`, `src` | takes one glob                                                                                                                                            |

The code is `native/crates/eess-ts-native/src/eval/allows_all.rs`.

## Verification

- [x] Red first, through the public door of eess-ts 1.4.0: `'src/**', '!src/old/**'` found 0 over an importer in `src/old`, and the two steps found it.
- [x] Each finding is taken at its word, with what it says to write put in its place, over an importer that had passed: `packages/ts/tests/a-negated-glob-of-who-may-import-is-told.test.ts`, for each kind of beginning, and `native/crates/eess-ts-native/src/eval/allows_all/tests.rs`. Each quiet row has the answer of 1.4.0.
- [x] **The run of random globs of [bug 1260](./1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md), for who imports**, judged by eess-ts 1.4.0's own answer. 5,000 lists of 66 forms: 1,744 told, asked over 4,632 files made to fit the `!` globs, 640 of them with a `!` that names one, and none of the 1,744 finds an importer. For `onlyImportFrom()`, which has the same function, 1,500 lists again: 582 told, none finds an import. In a third run, over 26 importers in two layouts, what the finding says to write was applied for 6,982 told lists: each importer that a `!` names as it is written is found. That a run can be red: of 1,500 lists, told or not, 49 find an importer. The first draft of this fix was red in such a run: `'src/**', '!src/{**,x}/**'` finds an importer in `src/.hidden`, for a star in braces matches a name with a dot before it, and `src/**` does not. Such a glob is not read now.
- [x] Each branch that decides, for both conditions, broken by itself: 42, each red. One was green at first, for want of a test, which is there now.
- [x] No recorded answer changed: none of the recorded rules has the form.

Deferred: none
