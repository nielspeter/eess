# Bug 0690: eess-py judges an `elif` chain CPython refuses as too complex

## Status

- **State:** Draft — reproduced 2026-12-12 on the branch `eess-py`, recorded as the nesting case
  `elif-5963.py` (a known difference citing this record). Needs a decision before a fix.
- **Severity:** Medium — eess-py gives a verdict on a file Python cannot compile, so a rule may pass over
  it; the project still fails wherever Python loads the file.
- **Origin:** self-found · the testing review of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s section A, second round (2026-12-12).
- **Reported:** 2026-12-12

## Symptom

`if a: pass` followed by 5,963 `elif a: pass` clauses is refused by CPython 3.12.15, 3.13.16 and 3.14.4
as `MemoryError: Parser stack overflowed - Python source too complex to parse`; 5,962 are accepted. CPython 3.15.0 refuses one fewer, 5,962 (recorded 2026-12-13): the limit moves between versions, a
further reason no count of eess-py's can follow it.
eess-py-native parses both as valid modules.

## Reproduction

`cargo test -p eess-py-native --test parse_cases` with the three `elif-5963.py` entries taken out of
`native/conformance/cases/py-parse/nesting/known-differences.json` (inputs written by
`record/py/nesting_inputs.py`).

## Root cause

CPython's parser charges each `elif` a level of its own recursion, so a long chain is too complex for
it. Ruff's parser builds the chain as a flat list of clauses, so the tree is shallow, the depth guard of
[spike 0687](../spikes/0687-how-eess-py-survives-deeply-nested-python.md) does not see it, and no stack
is at risk. The spike measured that no depth count reproduces CPython's "too complex" limit; this is a
shape it did not sweep.

## Fix

Not decided. Counting each `elif` toward the 100-level guard would decline real code with long
`elif` chains, which CPython compiles. The choices are to decline a chain past CPython's own count for
that shape (5,963, measured on three versions), to leave it judged and say so in [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)'s clause 6 as
proposed, or something else; a sweep of the other flat shapes CPython charges per element
(comparisons, `and`/`or`, decorators, implicit concatenation) comes first.

## Verification

- [ ] The decision recorded here, and `elif-5963.py` answered by it.
- [ ] `cargo test -p eess-py-native` green.

Deferred: none.
