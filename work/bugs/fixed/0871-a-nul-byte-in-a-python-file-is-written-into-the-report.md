# Bug 0871: a NUL byte in a Python file is written into the report

## Status

- **State:** Fixed — 2026-12-22, on the branch `eess-py-parser-grammar`: a character no token starts with is said by its number.
- **Severity:** Low — the verdict is right (red, on the file's line); its words hold a raw NUL, so `grep` takes a saved
  report for a binary file, and a terminal shows nothing where the reason is.
- **Origin:** self-found · [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 61
- **Reported:** 2026-12-22 · **Fixed:** 2026-12-22

## Symptom

`X = 1` and a NUL byte in a module: the finding's message is `app/domain/user.py` has no facts: a syntax error (Got
unexpected token, and then the byte itself (`\x00`). CPython says "source code string cannot contain null bytes".

## Root cause

The parser's message quotes the character it did not expect, and `why_no_facts` (`native/crates/eess-py-native/src/project.rs`)
wrote the parser's words as they were.

## Fix

A NUL byte is said as CPython says it since [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 8. Every other character that no token starts
with is, since its task 7, part (a): `invalid non-printable character U+0007`, and `invalid character '€' (U+20AC)` of one CPython prints, which
is a table of the version's own Unicode ([`src/characters.rs`](../../../native/crates/eess-py-native/src/characters.rs)).

## Verification

- [x] `test_fail_closed.py`'s rows "a file with a NUL byte" and "a file with another control character" hold the whole of the words.
- [x] The inputs `character-*.py` of `py-parse/grammar`, a control character, a line separator and a delete among them, are answered as each
      CPython answers, by words, line and column.

Deferred: none.
