# Bug 0862: eess-py does not read `<>` under `from __future__ import barry_as_FLUFL`

## Status

- **State:** Draft
- **Severity:** Low — the feature is a joke of PEP 401's, and of the 10,405 files of the wide comparison only a test of Ruff's names it, and writes neither sign. A file with `<>` is refused, though Python
  runs it (red, with its line), and one with `!=` is judged, though Python refuses it.
- **Origin:** self-found · [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 7, CPython's own tests of its grammar
- **Reported:** 2026-12-22

## Symptom

```python
from __future__ import barry_as_FLUFL
2 <> 3
```

CPython 3.12 to 3.15 run it. eess-py's finding says that the file has no facts, a syntax error on line 2. With `2 != 3` in its place CPython says
`with Barry as BDFL, use '<>' instead of '!='`, and eess-py reads the file.

## Root cause

CPython's tokenizer reads `<>` and `!=` as one token, and its parser asks the feature which of the two it takes. Ruff's lexer has no `<>`.

## Fix

None planned: it takes a patch of the vendored lexer and parser for a feature nobody uses ([spike 0861](../spikes/0861-what-eess-py-needs-to-refuse-what-each-cpython-refuses.md) left it out by
choice). It is recorded so that the two sources that show it, of lines 3607 and 3611 of `test_syntax.py` in `py-parse/cpython`, have an owner.

## Verification

- [ ] The eight entries of `py-parse/cpython/known-differences.json` that cite this record are gone.

Deferred: none.
