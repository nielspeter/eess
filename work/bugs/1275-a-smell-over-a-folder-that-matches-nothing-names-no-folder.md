# Bug 1275: a smell rule whose inFolder() matches no file is refused without naming the glob

## Status

- **State:** Draft. Reproduced through the public door on the packages of the coming release.
- **Severity:** Low. The run fails, so nothing passes. The message says what is wrong and not which glob, in words about the engine.
- **Origin:** self-found, running the examples of the guide for [bug 1273](./fixed/1273-examples-of-the-guide-that-do-not-run.md)
- **Reported:** 2026-12-30

## Symptom

```ts
smells.inconsistentSiblings(p).inFolder('**/nowhere/**').forPattern(call('x')).check()
```

```
eess-native declined rule "(no id)" (rule-kind-not-ported): an inFolder() glob that matches no file (the discovery diagnosis is not ported)
```

| the rule                                                         | the answer                                                |
| ---------------------------------------------------------------- | --------------------------------------------------------- |
| `duplicateBodies`, one glob, no such folder                      | a finding that names the glob, and says what may be wrong |
| `duplicateBodies`, one glob that begins with `./`, `../` or `*/` | refused, no glob named, on 1.4.0                          |
| `duplicateBodies`, two globs, neither matches                    | refused, no glob named                                    |
| `duplicateBodies`, one glob, a folder that holds no TypeScript   | refused, no glob named                                    |
| `inconsistentSiblings`, one glob or two, none matches            | refused, no glob named                                    |
| either, two globs, one matches a folder with nothing to compare  | a finding: the rule examined 0 of them                    |

## Root cause

`native/crates/eess-ts-native/src/smells.rs`. The diagnosis of a discovery glob is asked for `duplicateBodies` with exactly one glob, and only where that glob can match nothing at all. Everything else is an `Err` with a fixed text, which has the globs at hand and does not say them.

## Fix

Not decided. The finding of the first row for each of them, with every glob that matches nothing named; or, less, the globs in the text of the refusal.

## Verification

- [ ] Red test written first, through the public door: each refused row of the table names its globs.
