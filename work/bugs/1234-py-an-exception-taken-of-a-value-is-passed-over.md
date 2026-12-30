# Bug 1234: py: `except held.Error`, where `held` is what a call gives, is passed over in silence

## Status

- **State:** Draft
- **Severity:** Medium — a false green, in a rare form. The bare name of the same call is told as not known.
- **Origin:** met · 2026-12-30, the review of [proposal 045](../proposals/045-py-a-class-is-a-subject-of-its-own.md), on eess-py 1.1.2
- **Reported:** 2026-12-30

## Symptom

```python
held = make()
Plain = make()

try: ...
except held.Error: raise   # nothing is said

try: ...
except Plain: raise        # whether `except Plain` catches broadly is not known: what `Plain` holds is not read
```

`except_handlers(p).that().catch_broadly().should().not_exist()` neither selects the first handler nor says that it cannot tell. Run on eess-py 1.1.2 and Python 3.13.

## Root cause

A member of a name does not carry on that the name is a value nobody reads (`Node::Part`, `native/crates/eess-py-native/src/names/walk.rs:556`), by the reviewer's reading.

## Fix

Not built. It is task 2 of [plan 1235](../plans/1235-eess-py-a-class-is-a-subject-of-its-own.md): a member of what is not known is not known. To count first: how many findings that adds over the corpus, since nothing waives one.

## Verification

- [ ] Red test written first: the two handlers above.

Deferred: none
