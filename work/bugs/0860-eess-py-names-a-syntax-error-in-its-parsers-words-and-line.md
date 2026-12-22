# Bug 0860: eess-py names a syntax error in its parser's words and line, not Python's

## Status

- **State:** Draft
- **Severity:** Low — the file is refused, as Python refuses it, and the finding names it; the line is another one in 1 of 100
  sources of the corpus and in 1 of 200 of CPython's own tests, and the words are seldom Python's.
- **Origin:** self-found · [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 10, the parser corpus replayed against four interpreters
- **Reported:** 2026-12-22

## Symptom

```python
try:
   x = 34
```

CPython says `expected 'except' or 'finally' block` on line 2, on every version. eess-py says ``Expected `except` or `finally` after `try` block`` on line 3.

Of the 565 sources of the corpus (`native/conformance/cases/py-parse/ruff`) both refuse 349 at the parse on 3.12, 337 on 3.13, 331 on 3.14 and 317 on 3.15. The line
differs in 4 of them on each. Where it is the same, the words differ in 252, 251, 256 and 257, two thirds of them where CPython says no more than `invalid
syntax`. Of the 5,363 sources of CPython's own tests (`py-parse/cpython`) both refuse 2,786, 2,742, 2,708 and 2,595; the line differs in 15, and in 16 on 3.15, and the
words in some 2,250.

**Mended since**, with [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 7, part (a): the line and the words of a bracket never closed, closed by another or never opened, of a
string never ended, of a character no token starts with, of a number and of an indentation. They were 17 of the corpus's 21 lines.

## Root cause

The error is Ruff's parser's, which recovers from an error and goes on, with a sentence for each; CPython's
grammar has rules of its own for what it words. What eess-py refuses itself (the tokenizer's errors, the forms of task 5, the escapes of task 6, the grammar
of a version, what a source's bytes are in) is in CPython's words and place, and compared so.

## Fix

Not decided. **The words** would be a copy of the invalid rules of CPython's grammar, version by version, and Ruff's sentence often says
more than `invalid syntax` does. **The lines** that are left are one apart, of a block that is missing or a line that breaks off.

## Verification

- [ ] The entries of `py-parse/ruff/known-differences.json` that cite this record are gone, but those a decision keeps.
- [x] A rule over a file with a bracket never closed names the bracket's line, on each version (`py-parse/grammar`, `bracket-*.py`; `test_fail_closed.py`).

Deferred: none.
