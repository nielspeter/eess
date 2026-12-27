# Bug 0689: `yield` and a comma inside a bracket of an f-string's field is worded otherwise than CPython

## Status

- **State:** Draft — reproduced 2026-12-12 on the branch `eess-py`; the two cases are recorded and listed as
  known differences in `native/conformance/cases/py-parse/forms/known-differences.json`.
- **Severity:** Low — both sides answer a syntax error, so no verdict differs; the message and its column do.
- **Origin:** self-found · the testing review of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s tasks 1–5 (2026-12-12) found the `yield`
  check firing inside an f-string with the wrong message; probing CPython around it found these two.
- **Reported:** 2026-12-12

## Symptom

A bare `yield` followed by a comma is a syntax error CPython words by where it stands. Directly in an
f-string's replacement field (`f'{yield, 1}'`) eess-py-native now gives CPython's message at CPython's
comma. Inside a bracket the field's expression opened, it does not:

| source (in a function) | CPython 3.12, 3.13, 3.14                                       | eess-py-native                                                  |
| ---------------------- | -------------------------------------------------------------- | --------------------------------------------------------------- |
| `x = f'{(yield, 1)}'`  | `f-string: expecting a valid expression after '{'`, at the `(` | `invalid syntax`, at the comma                                  |
| `x = f'{g(yield, 1)}'` | `f-string: expecting '=', or '!', or ':', or '}'`, at the `(`  | `Yield expression cannot be used here` (Ruff's), at the `yield` |

## Reproduction

`cargo test -p eess-py-native --test parse_cases` with the two entries of bug 0689 taken out of
`cases/py-parse/forms/known-differences.json`: the inputs `yield-then-comma-in-fstring-parentheses.py`
and `yield-then-comma-in-fstring-call.py` differ on all three versions.

## Root cause

Inside a replacement field CPython reports the error after the longest expression the field could
still begin: at the field's first bracket when nothing comes before it ("expecting a valid expression
after '{'"), otherwise after the longest valid prefix (`f'{a + (yield, 1)}'` at the `+`,
`f'{g(yield, 1)}'` at the `(`). Measured on ten such sources, the same on all three versions. Deciding
"the longest valid prefix" takes an expression parser, not the scan of tokens `checks.rs` makes
(`field_around`), so the scan answers only a field's own level. The call case is Ruff's own error,
which comes before the check.

## Fix

Not decided. Either find the prefix from the tree Ruff recovers, or decline the form inside a field's
bracket by name. Both need more of CPython's answers recorded first (ten sources were probed, two are
recorded).

## Verification

- [ ] The two cases answer as CPython does, and their known entries are removed.
- [ ] `cargo test -p eess-py-native` green.

Deferred: none.
