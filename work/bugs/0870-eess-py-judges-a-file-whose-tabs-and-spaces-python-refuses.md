# Bug 0870: eess-py judges a file whose tabs and spaces Python refuses

## Status

- **State:** Draft
- **Severity:** Low — a file no Python runs is judged as one, and passes; the project fails wherever Python
  imports it, as in [bug 0694](./0694-eess-py-judges-code-cpython-refuses-when-it-compiles-it.md).
- **Origin:** self-found · [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 61, running each of the nine rejected files of
  [spike 0417](../spikes/0417-which-engine-reads-python-for-eess-py.md)'s Result 3 through `rule.check()`
- **Reported:** 2026-12-22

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

Ruff's lexer compares two indentations by a column in which a tab is 2 wide, and by a count of characters
(`vendor/ruff/ruff_python_parser/src/lexer/indentation.rs`). CPython compares a column in which a tab goes to the
next multiple of 8, and one in which it is 1 wide. Eight spaces are deeper than one tab by both of Ruff's, and by one of
CPython's only. It is none of the three forms of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 5, and no input of the `py-parse` cases holds one.

## Fix

Not built. It is of the kind [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s tasks 5 to 7 own: a form Ruff's parser accepts and CPython refuses.
The indentation of each line compared as CPython's tokenizer compares it, and refused with its message and place.

## Verification

- [ ] The file above, and one whose line returns to an outer block by the other mix, recorded as `py-parse` inputs
      under each Python and answered as CPython answers.
- [ ] It is a row of `packages/py/tests/test_fail_closed.py`, with the two that [bug 0694](./0694-eess-py-judges-code-cpython-refuses-when-it-compiles-it.md)
      holds (`return` outside a function, an argument named twice).
