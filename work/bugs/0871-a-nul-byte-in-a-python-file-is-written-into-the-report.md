# Bug 0871: a NUL byte in a Python file is written into the report

## Status

- **State:** Draft
- **Severity:** Low — the verdict is right (red, on the file's line); its words hold a raw NUL, so `grep` takes a saved
  report for a binary file, and a terminal shows nothing where the reason is.
- **Origin:** self-found · [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 61
- **Reported:** 2026-12-22

## Symptom

`X = 1` and a NUL byte in a module: the finding's message is `app/domain/user.py` has no facts: a syntax error (Got
unexpected token, and then the byte itself (`\x00`). CPython says "source code string cannot contain null bytes".

## Root cause

The parser's message quotes the character it did not expect, and `why_no_facts` (`native/crates/eess-py-native/src/project.rs`)
writes the parser's words as they are.

## Fix

Half built. A NUL byte is said as CPython says it since [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 8. Left: any other control character the
parser quotes, which is still written as it is.

## Verification

- [ ] `test_fail_closed.py`'s row "a file with a NUL byte" holds the whole of the words, and no control character is in
      the message.
