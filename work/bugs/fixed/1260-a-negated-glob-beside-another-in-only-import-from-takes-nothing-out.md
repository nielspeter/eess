# Bug 1260: a `!` glob beside another in `onlyImportFrom()` takes nothing out

## Status

- **State:** Fixed — 2026-12-30, on `a-negated-glob-beside-another-is-told`: a rule with such a glob fails, and says which two steps to write.
- **Severity:** High. **A false green**, in released code, for a list that reads as a real rule: `onlyImportFrom('src/**', '!src/infra/**')` reads as "from `src`, but not from `src/infra`", and an import from `src/infra` passes.
- **Origin:** a review of the branch of [bug 1207](./1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md), 2026-12-30
- **Reported:** 2026-12-30 · **Fixed:** 2026-12-30

## Symptom

As it was in 1.4.0. A module that imports `../infra/db.js`, on eess-ts 1.4.0:

| the rule                                    | the answer  |
| ------------------------------------------- | ----------- |
| `onlyImportFrom('!src/infra/**')`           | found 1     |
| `onlyImportFrom('src/**', '!src/infra/**')` | **found 0** |
| `onlyImportFrom('src/!(infra)/**')`         | found 1     |

No rule of this repository or of three real projects has it today: of their 1,252 requests, 3 hold an `onlyImportFrom()`, and none of these has a `!`.

**What to write today**, two steps, tried on eess-ts 1.4.0:

```ts
modules(p).should().onlyImportFrom('src/**').andShould().notImportFrom('src/infra/**')
```

`onlyImportFrom('src/!(infra)/**')` finds the import too, and it finds more than was meant: it refuses `src/infra2` as well, for picomatch reads `!(infra)` before a `/` as no name that starts with `infra`.

## Root cause

An import is allowed where any one of the globs matches it, and `!src/infra/**` matches everything but `src/infra`. So a second glob can only allow more: `src/**` allows what the `!` was to take out. Two `!` globs allow everything between them, for each allows what the other names.

## Fix

**What a glob matches is as it was. A rule with a `!` beside another glob in `onlyImportFrom()` has a configuration finding**, one for each step, which says to write two steps with the author's own globs in them:

```text
A glob of this rule's import condition takes nothing out: an import is allowed where any one of the step's globs allows it.
Beside another glob, "!src/infra/**" keeps out no import that the other allows, and allows each that it does not name. Write
two steps: .onlyImportFrom("src/**").andShould().notImportFrom("src/infra/**").
```

It is the finding of [bug 1207](./1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md) for the form beside it, and nothing lowers it. A folder or a scope with no `/**` is written in the second step with it. Two `!` globs with no other are told too, and there one step takes their place, `.notImportFrom("src/infra/**", "kit")`. The step's own `ignoreTypeImports` is in what is to be written. The globs may be a preset's options, the `shared` of `layeredArchitecture()` and of `strictBoundaries()`: there the finding says to take the `!` out of the options and to write a rule beside the preset.

**Told too:** a glob with no part in what the `!` names, `onlyImportFrom('src/shared/**', '!src/infra/**')`. It reads as "`src/shared` alone", and it allowed each import that is not from `src/infra`.

**Not told, for it is right today:**

- a `!` alone, and one that is written twice;
- **a `!` beside exceptions to it**: each other glob is a part of what the one `!` names. `onlyImportFrom('!src/infra/**', 'src/infra/index.ts')` allows all but that folder, and its index, and no other reading of it makes sense. `strictBoundaries({ shared: ['!src/**'] })` makes such a rule of each boundary. The two globs are compared by themselves, on paths made of them, and not by the files that the project happens to have.

**Left for a 2.0:** to read the list as people read it, a `!` taking out of what the others allow. It changes what a green rule means.

`onlyBeImportedVia()` reads its globs the same way: [bug 1222](../1222-a-negated-glob-beside-another-in-only-be-imported-via-lets-in-what-it-names.md).

The code is `native/crates/eess-ts-native/src/eval/bare_folder.rs`.

## Verification

- [x] Red first, through the public door of eess-ts 1.4.0: `'src/**', '!src/infra/**'` and two `!` globs found 0 over the import, and the two steps found 1. The tests are `packages/ts/tests/a-negated-glob-beside-another-is-told.test.ts`, `check()`, `warn()`, `eess-ts check` and both presets with them.
- [x] Each form that is told, with the steps that the finding says to write put in its place, over an import of what is in the folder: `native/crates/eess-ts-native/src/eval/bare_folder/tests.rs`.
- [x] Each branch that decides, broken by itself: 18, each red.
- [x] `strictBoundaries()` with `shared: ['!src/**']` was told at first, and is right: it writes a boundary's folder from the disk's root, and the `!` is written from the project's. Both are read from the project's folder now, and the test of that preset holds it.
- [x] No recorded answer changed: none of the recorded rules has the form.
- [x] One test of the crate held the wrong green itself: `onlyImportFrom('!./legacy*', '**/ui/**')` was asserted to pass over the import of the legacy file (`a_condition_that_an_import_meets_past_a_bang_is_told`, `native/crates/eess-ts-native/src/eval/by_text/tests.rs`). It asserts this finding now, and that the second of the two steps is told what to write for the path. Its other half, `dependOn()`, is as it was: that condition asks for one import that any of its globs names.

Deferred: none
