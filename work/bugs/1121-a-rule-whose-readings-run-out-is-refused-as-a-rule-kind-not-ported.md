# Bug 1121: a rule whose readings run out is refused as "rule-kind-not-ported", naming neither the bound nor what was still wanted

## Status

- **State:** Draft. Read from the code; reached through the public door only by
  [bug 1111](./fixed/1111-have-table-rows-satisfying-with-a-row-function-is-refused-past-sixteen-rows.md), which is fixed, so no
  input that reaches it is known today.
- **Severity:** Low. It fails closed (a refusal, which fails the run), and after
  [bug 1111](./fixed/1111-have-table-rows-satisfying-with-a-row-function-is-refused-past-sixteen-rows.md) no reader of eess-md is
  known to need a reading for each element. What is wrong is what the refusal says, should a rule ever meet it.
- **Origin:** self-found · the fix of [bug 1111](./fixed/1111-have-table-rows-satisfying-with-a-row-function-is-refused-past-sixteen-rows.md),
  whose record asked that a rule that runs out say so, 2026-12-28
- **Reported:** 2026-12-28

## Symptom

A rule of eess-md that calls the caller's functions is read in rounds, and past 16 rounds it is declined
(`native/crates/eess-md-native/src/judge.rs`, the loop of `judge_with`):

```
eess-native declined rule "…" (rule-kind-not-ported): a hand-written function whose arguments did not settle in 16 rounds
```

Against [ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md): running out is never a pass
(rule 1 is met), but the refusal does not name what consumed the budget (rule 4): which function was still asked, of
how many values, and what the author can do. Its reason, `rule-kind-not-ported`, is that of a rule the engine has not
been taught, which this is not; and "arguments did not settle" reads as a fault of the function, which sent an adopter
the wrong way in [bug 1111](./fixed/1111-have-table-rows-satisfying-with-a-row-function-is-refused-past-sixteen-rows.md).

## Reproduction

None through a rule file today. Before [bug 1111](./fixed/1111-have-table-rows-satisfying-with-a-row-function-is-refused-past-sixteen-rows.md)'s
fix: its reproduction, 17 notes of one row.

## Root cause

The bound is one counter for every reader, and its refusal one sentence. The loop holds what was still wanted when
it stopped (`take_wanted`, `take_wanted_preds`, `take_wanted_writes`: each function with the values asked of it) and
says none of it.

## Fix

Not built; the direction only. The refusal says that a bound was met, which bound (16 readings), which function was
still being asked and of how many values in the last reading, and what to do (a function whose arguments depend on
its own earlier answers more than 16 deep is not judged). Whether it takes a reason of its own is a decision:
[ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5's list of reasons is
closed.

Why not in [bug 1111](./fixed/1111-have-table-rows-satisfying-with-a-row-function-is-refused-past-sixteen-rows.md)'s fix: that
fix takes the rows of a table out of the bound's reach, so the path it mends can no longer run out; the sentence is
every reader's, and a new reason is a decision about a closed list.

## Verification

- [ ] A rule that runs out is refused by a sentence that names the bound, the function still asked and what was wanted of it.
- [ ] The reason is one that says a bound was met, or `rule-kind-not-ported` is kept by a decision that says why.

Deferred: none
