# Bug 0859: a decorated function's frame does not reach its `def`, and a waiver above the `def` waives nothing

## Status

- **State:** Fixed — 2026-12-22, by task 42 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), on the branch `eess-py-report`. From the adopter's review of task 43 (its finding 6).
- **Severity:** Medium — the lines a finding shows are not the ones it is about, and a waiver written where Python's own tools
  put one is refused with a text that is wrong for its author. Nothing goes green.
- **Origin:** self-found · the review of the pull request that built task 43
- **Reported:** 2026-12-22 · **Fixed:** 2026-12-22

## Symptom

Five lines of decorators stand above `def total(items):` on line 9:

```
`total` has no type hint for `items`, its return
packages/web/src/web/x.py:4 — total
  > 4 | @functools.lru_cache(
    5 |     maxsize=None,
    6 | )
    7 | @functools.wraps(print)
```

The `def` is not in the frame. A waiver on the line above the `def` fails with "covers only the NEXT line", though the next line is
the `def`. ruff, mypy and `ast` give the `def`'s line.

## Reproduction

Not yet a test. `functions(p).should().have_type_hints()` over the function above.

## Root cause

A function's line is its first decorator's: [spike 0695](../../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md)'s decision, and it
stays. The frame is three lines each side of a finding's line, and the kernel reads a waiver by the line alone, so neither knows
that the function's own line is another.

## Fix

A finding keeps the last line of what it is about beside its line (`Violation::to_line`, which no report writes). A decorated
function's frame reaches its `def`, unless its decorators are more than twenty lines, and a waiver above any line from the first
decorator to the `def` waives it. The line itself stays the first decorator's.

A waiver between two decorators waives too. The record as it was filed wanted it refused; but it stands above a line of what the
finding is about, there is nothing else it could mean, and a refusal would only send its author one line up or down.

## Verification

- [x] Red first: the frame above ends at line 9, and a waiver on line 8 waives the finding, on the engine of task 43 neither
      (`native/crates/eess-py-native/tests/rests.rs`).
- [x] A waiver above the first decorator still does, and one inside the function's body still waives nothing (the same test).

Deferred: none
