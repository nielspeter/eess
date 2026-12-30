# Bug 1213: a mark of the names walk is made and read by nobody, and ten sabotage rows hold nothing

## Status

- **State:** Draft. Confirmed against the source.
- **Severity:** Low. No answer is wrong. Ten rows of the sabotage matrix read as guards and can never go red.
- **Origin:** the sabotage rows of [bug 1233](./fixed/1233-py-a-base-in-a-classs-body-is-read-as-the-modules-class.md), 2026-12-30
- **Reported:** 2026-12-30

## Symptom

The rows of `native/crates/eess-py-native/tests/sabotage.py` whose names begin with `stores:` and that break `src/names/walk.rs`. Five of them were asked of the unit tests, the facts and five recorded sets, and all five survived. Two of the
five were then asked of every recorded set, and survived again. The rule laws were not asked: nine minutes a row, for a question that the source answers.

## Root cause

They break how `Ground.besides` is made ("whether it may be anything else than `modules` say"), and `Placed.hidden`, which only it reads. Nothing outside the walk reads `Ground.besides`: `git grep '\.besides'` over the crate's `src` finds
where it is made, handed on and compared, and the reads of another field of that name (`Bound.besides`). Its reader was the fact of the names that code sets on a module from elsewhere, which went by the owner's ruling of 2026-12-23
([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended). The mark and its rows stayed.

## Fix

Take out `Ground.besides`, `Placed.hidden` and `is_hidden`, and retire the rows with that reason. A solver that compares less settles sooner, so the answers and the time are held against the recorded sets.

## Verification

- [ ] The matrix holds no row that breaks a mark without a reader.
- [ ] Every recorded set answers as before.
