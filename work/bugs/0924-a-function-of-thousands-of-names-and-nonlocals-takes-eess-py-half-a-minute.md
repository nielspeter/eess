# Bug 0924: a function of thousands of names, each declared `nonlocal` in a function of its own, takes eess-py half a minute

## Status

- **State:** Draft
- **Severity:** Low — the answer is right and comes late, over a shape nobody writes: Python itself takes 5 to 11 s to compile the file. No real file was found to be slow: Django's 2,283 take 2.7 s of processor time.
- **Origin:** the enforcement review of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 7 (2026-12-23); older than that task
- **Reported:** 2026-12-23

## Symptom

One function that binds `n` names and holds `n` functions, each with `nonlocal` of one of them and nothing else. Processor time to read its facts, and for CPython to compile it:

| `n`   | source | eess-py | CPython 3.12 | CPython 3.14 |
| ----- | ------ | ------- | ------------ | ------------ |
| 1,000 | 53 KB  | 0.9 s   | 0.1 s        | 0.3 s        |
| 2,000 | 110 KB | 3.9 s   | 0.6 s        | 1.4 s        |
| 5,000 | 281 KB | 27.2 s  | 5.0 s        | 11.3 s       |

## Root cause

It is CPython's own: its symbol table hands every scope a copy of the set of names bound around it (`analyze_child_block` of `Python/symtable.c`), so `n` functions under `n` names take `n²`. `analyze` (`src/scopes.rs`) does the
same with sets of `String`, and a copy of one copies each name's text, where CPython's copies a pointer.

## Fix

Not designed: the names around a scope looked up in the scopes themselves, or sets that share their text. A table that is CPython's step by step is what makes the walk easy to hold against it, so the order of its errors must not move.

## Verification

- [ ] The function of 5,000 names is read in no more time than CPython 3.12 takes to compile it.

Deferred: none.
