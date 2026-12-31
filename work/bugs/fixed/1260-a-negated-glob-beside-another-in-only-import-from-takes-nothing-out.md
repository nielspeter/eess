# Bug 1260: a `!` glob beside another in `onlyImportFrom()` takes nothing out

## Status

- **State:** Fixed — 2026-12-30, on `a-negated-glob-beside-another-is-told`: a rule that can find nothing for such a glob fails, and says what to write. What is left silent is in "Known limits", and is [plan 1249](../../plans/1249-a-dead-target-is-a-finding.md)'s to decide for a 2.0.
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

**What a glob matches is as it was. An `onlyImportFrom()` that can find nothing because of a `!` has a configuration finding**, one for each step, which nothing lowers, and which says what to write with the author's own globs in it:

```text
A glob of this rule's import condition takes nothing out: an import is allowed where any one of the step's globs allows it.
Each import that "!src/infra/**" names is allowed by "src/**", and it allows every other, so the step can find none. Write two
steps: .onlyImportFrom("src/**").andShould().notImportFrom("src/infra/**").
```

**It rests on proof, never on a guess of what was meant.** The step finds what every `!` names and no other glob allows. That is nothing where another glob covers a `!`: it is some names and then `/**`, and the `!` goes on from the same names, `'src/**', '!src/infra/**'`, or it is `'**'`. Whatever the text says, nothing is told of a step that finds an import of the project.

**What to write is always the same two steps**: this one without its `!`s, and `.notImportFrom()` of each of them as it was written. A folder's own path and a scope are written with `/**`, for an import is of neither by itself ([bug 1207](./1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md)). Where the list has a glob besides the one that covers, that may be an exception to a `!`. The second step forbids it too, which is a red that is seen, and the finding says how to keep one: `.onlyImportFrom("!src/infra/**", "<the exception>")` in its place.

**Only a glob that is known is read**, on both sides: between two slashes it has a plain name, `*` or `**`, or a pair of braces, one in the glob, with plain names in it, and before it all it may have the `/` of an absolute path. It is a list of what is let in. Of a glob with anything else, a star beside a letter, a `?`, a class, an extglob, an escape, a brace in a brace, nothing is told. Two readings that left out what was known to be wrong were each found wrong by the next form: in `'{src/,lib/}**'` the star after the brace crosses no slash, so with `'!src/infra/**'` beside it that is a right rule, and it was told in a project that does as it says. And what a brace has first is not always read as it reads ([bug 1225](../1225-a-glob-that-begins-with-a-brace-is-read-as-a-path-from-the-project-whatever-is-in-it.md)).

**In the presets** it is asked of the caller's `shared` alone. `layeredArchitecture()` and `strictBoundaries()` write the folder of the rule before it. Of `shared: ['!src/features/**']` the rule of `src/features` finds nothing, and those of the other folders find each import of it, which is what is meant.

### Known limits

Each of these is as silent as before. It finds fewer imports than it reads as, and the text does not prove that it finds none:

- `'src/shared/**', '!src/infra/**'`: finds an import from `src/infra`, and none from anywhere else outside `src/shared`;
- `'src/app/**', '!**/*.test.ts'`: finds an import of a test outside `src/app`, and no other;
- `'src/**', '!**/infra/**'`: finds one of an `infra` outside `src`;
- `'!src/**', '!src/infra/**'`: finds what is in `src/infra`, and nothing else of `src`;
- `'!src/infra/**', '!src/old/**'`: finds an import that is in both by its two names, of the package or alias that it is written as and of the file that it leads to. A project may have none, and no text of two globs shows it: a package's `exports`, and `paths` and `baseUrl` of a tsconfig, may lead from any name to any file. What to write is `.notImportFrom('src/infra/**', 'src/old/**')`;
- `'**', '!**/*.{test,spec}.ts'`, `'src/**', '!src/[id]/**'`, `'src/**', '!./src/infra/**'` and any other glob that is not read: finds nothing. `'**', '!**/*.test.ts'` was one of these, and is told since [bug 1227](./1227-a-negated-glob-with-a-star-beside-letters-is-not-told-of-under-another.md);
- `'src/**/*.ts', '!src/infra/**'`, and any cover that does not end in `/**`.

And one of what it says to write: a `!` that names no import by itself, `'**', '!src'` or `'**', '!in*'`, where a name alone is a package's, is told, and the `.notImportFrom('src')` that it is given finds none either. It is as its author wrote it.

**Left for a 2.0** ([plan 1249](../../plans/1249-a-dead-target-is-a-finding.md)): to read the list as people read it, a `!` taking out of what the others allow, or to ask for the two steps. The first changes what a green rule means, the second turns a rule red that finds what it is meant to, `'!src/infra/**', '**/index.ts'`.

`onlyBeImportedVia()` reads its globs the same way: [bug 1222](./1222-a-negated-glob-beside-another-in-only-be-imported-via-lets-in-what-it-names.md).

The code is `native/crates/eess-ts-native/src/eval/allows_all.rs`.

## Verification

- [x] Red first, through the public door of eess-ts 1.4.0: `'src/**', '!src/infra/**'` and two `!` globs found 0 over the import, and the two steps found 1.
- [x] **Two designs were wrong, and a review found both.** The first told of each `!` beside another glob but for a part of it, and so of nine forms that find what they are meant to: `'!src/features/**', '**/index.ts'`, `'!**/node_modules/**', 'zod'`, an alias. The second told of two `!`s "that no import meets", which an import with two names does, and worked out what to write with braces and exceptions, which was blind for five forms. What is left is the one case that has a proof, and one plain advice. The review's table is a test, each quiet row with the answer of 1.4.0: `packages/ts/tests/a-negated-glob-beside-another-is-told.test.ts`.
- [x] Each form that is told, with what the finding says to write put in its place, over an import that had passed: there, for each kind of beginning (absolute, `./`, `**/`, from the project, a package, a scope), and in `native/crates/eess-ts-native/src/eval/allows_all/tests.rs`. A folder with an index and one with none, the step with its options, and both presets are among them.
- [x] **A run of random globs, judged by eess-ts 1.4.0's own answer.** 5,000 lists of 66 forms of what stands between two slashes (names, stars, classes, extglobs, braces with each of those in them, escapes, dots), joined by a slash or side by side, with 8 beginnings. 1,872 of them are told, and asked on 1.4.0 over 13,862 names made to fit the `!` globs: 1,761 have a `!` that names one, and none of the 1,872 finds an import. That the run can be red: of 1,500 such lists, told or not, 145 find an import on 1.4.0.
- [x] The review's own scripts on this build: 5,461 lists, 679 told, none of which finds an import. What the finding says to write, applied for 535 told lists with five known exceptions in each of two layouts: each import that a `!` names as it is written is found, the five exceptions are forbidden, as the finding says, and nothing else that no `!` names.
- [x] Each branch that decides, broken by itself: 30, each red. One was green at first, for want of a test, which is there now.
- [x] No recorded answer changed: none of the recorded rules has the form.

Deferred: none
