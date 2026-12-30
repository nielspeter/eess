# Bug 1223: `dependOn()` and a selection by `notImportFrom()` read a `!` glob beside another as everything else

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.4.0. No red test is written.
- **Severity:** High. **A false green**, in released code, for a list that reads as a real rule.
- **Origin:** self-found, building [bug 1222](./fixed/1222-a-negated-glob-beside-another-in-only-be-imported-via-lets-in-what-it-names.md): its root cause, asked of the other words of eess-ts that take several globs
- **Reported:** 2026-12-30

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

That of bugs [1260](./fixed/1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md) and [1222](./fixed/1222-a-negated-glob-beside-another-in-only-be-imported-via-lets-in-what-it-names.md): any one glob is enough, and a `!` matches all that it does not name. `dependOn()` is met by any import outside `src/log/old`, and `notImportFrom()` leaves out a module with any import other than `pub.ts`.

## Fix

Not decided. The finding of [bug 1260](./fixed/1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md) can say it, but two steps do not mend either: `dependOn('src/log/**')` and `dependOn('!src/log/old/**')` are each met by another import. What is to be written is one glob that has the exception in it, or for the predicate two selections, and each has to be tried before a finding may say it.

A `!` beside exceptions to it is right today, `dependOn('!src/log/**', 'src/log/index.ts')`, as in [bug 1260](./fixed/1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md).

## Verification

- [ ] Red test written first, through the public door, for the condition and for the predicate.
