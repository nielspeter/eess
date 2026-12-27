# Bug 0870: eess-py judges a file whose tabs and spaces Python refuses

## Status

- **State:** Fixed — 2026-12-22, on the branch `eess-py-parser-grammar`: an indentation is compared as CPython compares it.
- **Severity:** Medium — a wrong verdict: a file no Python runs is judged as one, and passes. Not High, for no code that
  Python runs is passed: the project fails wherever Python imports it, as in [bug 0694](../0694-eess-py-judges-code-cpython-refuses-when-it-compiles-it.md).
- **Origin:** self-found · [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 61, running each of the nine rejected files of
  [spike 0417](../../spikes/0417-which-engine-reads-python-for-eess-py.md)'s Result 3 through `rule.check()`
- **Reported:** 2026-12-22 · **Fixed:** 2026-12-22

## Symptom

CPython 3.12.15, 3.13.16, 3.14.8 and 3.15.0 refuse this file: `TabError` on line 3, "inconsistent use of tabs
and spaces in indentation". The second line is indented by a tab, the third by eight spaces:

```python
def f():
	if x:
        return 1
```

eess-py reads it as valid: `modules(p)….should().not_import(files("app/infra/**")).check()` passes, the file examined.

## Root cause

Ruff's lexer compared two indentations by a column in which a tab is 2 wide, and by a count of characters
(`vendor/ruff/ruff_python_parser/src/lexer/indentation.rs`). CPython compares a column in which a tab goes to the
next multiple of 8, and one in which it is 1 wide. Eight spaces are deeper than one tab by both of Ruff's, and by one of
CPython's only. It is none of the three forms of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 5, and no input of the `py-parse` cases holds one.

## Fix

In the lexer, where the levels are kept (`eess-py-native patch 6`, `src/lexer/indentation.rs` of the vendored parser): a tab goes to the next
multiple of 8, the other count stays a tab as 1, and two indentations that the two order differently are inconsistent, where the parser
read them as deeper or as deep. The line has an error of its own kind, told from an unindent that matches no level, and
[`src/tokenizer.rs`](../../../native/crates/eess-py-native/src/tokenizer.rs) says it in CPython's words at CPython's place. What a form feed and a
backslash do to an indentation is CPython's too.

Beside it, of the same comparison: an unindent that matches no level (`unindent does not match any outer indentation level`) is on the line
CPython names.

## Verification

- [x] The file above, and one whose line returns to an outer block by the other mix, recorded as `py-parse` inputs
      under each Python and answered as CPython answers: the 27 inputs `tabs-*.py` of `py-parse/grammar`, by words, line and column. One is known,
      by its words alone: an indented first line, which is the parser's error ([bug 0860](../0860-eess-py-names-a-syntax-error-in-its-parsers-words-and-line.md)).
- [x] 15,000 made sources of indentations by tabs, spaces, form feeds and backslashes answered as each of the four interpreters answers (scratch).
- [x] Its row in `packages/py/tests/test_fail_closed.py` (`REJECTED`), a strict expected failure until then, is a plain one.

Deferred: none.
