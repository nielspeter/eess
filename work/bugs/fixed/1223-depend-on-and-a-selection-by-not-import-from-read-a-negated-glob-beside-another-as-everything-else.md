# Bug 1223: `dependOn()` and a selection by `notImportFrom()` read a `!` glob beside another as everything else

## Status

- **State:** Fixed — 2026-12-31, on `a-negated-glob-in-depend-on-is-told`: both are told, by the proof of [bug 1260](./1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md).
- **Severity:** High. **A false green**, in released code, for a list that reads as a real rule. No rule at hand has such a list: `dependOn()` is used once in 372 rule files of 11 projects, a selection by `notImportFrom()` never, and none of their lists of imports has a `!`.
- **Origin:** self-found, building [bug 1222](./1222-a-negated-glob-beside-another-in-only-be-imported-via-lets-in-what-it-names.md): its root cause, asked of the other words of eess-ts that take several globs
- **Reported:** 2026-12-30 · **Fixed:** 2026-12-31

## Symptom

On eess-ts 1.4.0.

**The condition.** `src/app/order.ts` imports `src/infra/db.ts` alone. The rule is to say that it must import the log, and that an import of the old log does not count:

| the rule about `src/app/order.ts`                    | the answer  |
| ---------------------------------------------------- | ----------- |
| `satisfy(dependOn('src/log/**'))`                    | found 1     |
| `satisfy(dependOn('src/log/**', '!src/log/old/**'))` | **found 0** |
| `satisfy(dependOn('!src/infra/**', '!src/old/**'))`  | **found 0** |

**The predicate.** `src/app/l.ts` imports `src/log/log.ts`, has no default export, and is to have one, as each module that does not import `src/infra` is:

| the selection, before `.should().haveDefaultExport()`        | `l.ts`          |
| ------------------------------------------------------------ | --------------- |
| `.that().notImportFrom('src/infra/**')`                      | found           |
| `.that().notImportFrom('src/infra/**', '!src/infra/pub.ts')` | **passed over** |

The second reads as "does not import `src/infra`, but for `pub.ts`". It selects the modules that import nothing at all, and there are some in most projects, so the finding of a rule that examined nothing does not come.

## Root cause

That of bugs [1260](./1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md) and [1222](./1222-a-negated-glob-beside-another-in-only-be-imported-via-lets-in-what-it-names.md): any one glob is enough, and a `!` matches all that it does not name. `dependOn()` is met by any import outside `src/log/old`, and `notImportFrom()` leaves out a module with any import other than `pub.ts`.

## What to write instead, tried

Tried 2026-12-31 through the public door of eess-ts 1.4.0, over modules that import one thing, two and three. "Meant" is an import that another glob matches and the `!` does not name.

| the condition, for `dependOn('src/log/**', '!src/log/old/**')` | a module with one import     | a module with more                                     |
| -------------------------------------------------------------- | ---------------------------- | ------------------------------------------------------ |
| `dependOn('src/log/**')` and `notImportFrom('src/log/old/**')` | as meant                     | one that imports both is found: stricter, and seen     |
| `dependOn('src/log/!(old)/**')`                                | passes over `src/log/old.ts` | the same                                               |
| `dependOn('src/log/**')` and `dependOn('!src/log/old/**')`     | as meant                     | met by the old log and any other import: a false green |

| the selection, for `notImportFrom('src/infra/**', '!src/infra/pub.ts')`      | a module with one import   | a module with more                                                     |
| ---------------------------------------------------------------------------- | -------------------------- | ---------------------------------------------------------------------- |
| `or(predicateNotImportFrom('src/infra/**'), importFrom('src/infra/pub.ts'))` | as meant                   | one that imports `pub.ts` and `db.ts` is selected too: wider, and seen |
| `notImportFrom('src/infra/**')`                                              | leaves out one of `pub.ts` | the same: a false green stays                                          |
| `notImportFrom('src/infra/!(pub.ts)')`                                       | as meant                   | as meant                                                               |

One glob with the exception in it is no advice to give. `src/log/!(old)/**` does not match the file `src/log/old.ts` beside the folder, and `**/!(old)/**` matches what is in `old` too, each as picomatch has it.

## What is certain

Where another glob matches all that a `!` names, which the text of the two proves as in [bug 1260](./1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md), each import meets the list. Then `dependOn()` finds a module with no import and no other, and the selection holds such modules and no other. The proof of `onlyImportFrom()` was asked of the lists, and what it tells was judged in both words:

| lists                                                                                                                          | told | an import does not meet it | the two steps pass what is not meant | `or()` leaves out what is meant |
| ------------------------------------------------------------------------------------------------------------------------------ | ---- | -------------------------- | ------------------------------------ | ------------------------------- |
| random, 3,400, by eess-ts 1.4.0                                                                                                | 594  | 0                          | 0                                    | 0                               |
| as a person writes them, 483, by eess-ts 1.4.0                                                                                 | 389  | 0                          | 0                                    | 0                               |
| of the modules of Node, 750, by the engine with [bug 1279](./1279-a-ban-on-the-folder-events-is-red-for-node-events.md) mended | 101  | 0                          | 0                                    | 0                               |

Right today, and to stay silent:

- `dependOn('!src/log/**')`, and `dependOn('!src/log/**', 'src/log/index.ts')`;
- the selection `notImportFrom('!src/log/**')`, a module that imports nothing else, and `notImportFrom('!src/log/**', 'src/log/old/**')`, one that imports nothing else and nothing old.

Wrong and not proved, so silent too: two `!`, and a `!` that no other glob holds, `dependOn('src/log/**', '!src/infra/**')`. An import has two names and may be in both.

`importFrom()` as a selection and `notImportFrom()` as a condition read such a list in the same way, and select or find too much. That is no false green.

## Fix

**Both are told where another glob holds all that the `!` names**, by the proof of [bug 1260](./1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md) as it was, and nothing waives it. `not(importFrom())` is told as `notImportFrom()` is, and each of them in an `and()` or an `or()`.

- **The finding says what the rule still does**, for it is not nothing: `dependOn()` "finds only a module that imports nothing", and the selection "keeps only the modules that import nothing". So a module with no import is no proof against it. An import that no glob matches is.
- **It says to write the first row of each table, always the same, and how that differs**: "They also find a module that imports both", "It also selects a module that imports both". Each errs on the side that is seen. `dependOn()` with an exception to the `!` beside it is also told how to keep one.
- It stands in the place of what the rule finds, as each finding of a glob does. A module with no import is found again by the steps to write.

What the proof does not hold stays silent: two `!`, and a `!` that no other glob holds.

The code is in `native/crates/eess-ts-native/src/eval/allows_all.rs`.

## Verification

- [x] Red first, through the public door: 14 of the 23 tests of `packages/ts/tests/a-negated-glob-in-depend-on-is-told.test.ts` on the engine before. The nine others hold what is right today, and the known limits, and passed there too.
- [x] What a finding prints is run by `eess-ts check` as it is printed, put into a rule file, for both words and with their options.
- [x] As built, over 3,000 more random lists: 532 are told, the same in both words and in `onlyImportFrom()`. eess-ts 1.4.0 ran what each prints, as it is printed, over modules that import one thing and two: none passes what is not meant, and none leaves out what is.
- [x] Each branch that decides, broken by itself: 17 of 17 red, and the 3 of [bug 1222](./1222-a-negated-glob-beside-another-in-only-be-imported-via-lets-in-what-it-names.md) and [bug 1226](./1226-only-be-imported-via-is-told-it-can-find-none-of-an-importer-with-a-line-break-in-its-name.md) in the functions that changed.
- [x] No recorded answer changed: eess-ts's crate with its recorded cases, 30 targets.

Deferred: none
