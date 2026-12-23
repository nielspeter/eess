# Bug 0859: a decorated function's frame does not reach its `def`, and a waiver above the `def` waives nothing

## Status

- **State:** Draft — recorded 2026-12-22 from the adopter's review of task 43 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md) (its finding 6); built with task 42
- **Severity:** Medium — the lines a finding shows are not the ones it is about, and a waiver written where Python's own tools
  put one is refused with a text that is wrong for its author. Nothing goes green.
- **Origin:** self-found · the review of the pull request that built task 43
- **Reported:** 2026-12-22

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

A function's line is its first decorator's: [spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md)'s decision, and it
stays. The frame is three lines each side of a finding's line, and the kernel reads a waiver by the line alone, so neither knows
that the function's own line is another.

## Fix

A finding of a decorated function or class has the frame reach its `def`, and a waiver on the line above the `def` waives it, as
one above the first decorator does.

## Verification

- [ ] Red first: the frame above shows line 9, and a waiver on line 8 waives the finding.
- [ ] A waiver above the first decorator still does, and one above a decorator between waives nothing and says so.

Deferred: none
