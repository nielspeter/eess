# Bug 1033: eess-crossvalidate in Python reads a document through eess-md's private names

## Status

- **State:** Draft
- **Severity:** Low. Nothing is wrong today, and a break would be loud (`import eess_crossvalidate` fails). Owed before the first release to PyPI.
- **Origin:** review · the enforcement review of pull request 456 (task 120 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)), its small 3
- **Reported:** 2026-12-26

## Symptom

`packages/crossvalidate/python/src/eess_crossvalidate/_runtime.py` imports `_element` from `eess_md._runtime` to make the
`MdDocument` a function of the author's is handed, and so leans on its `{"$document": path}` form and on `Corpus._documents`,
`_read` and `_ticket` behind it. It imports `eess_md._steps` the same way. `eess-crossvalidate` asks for `eess-md>=1.0.4` with no
upper bound, so a later eess-md that renames one of these breaks every installed eess-crossvalidate.

## Root cause

eess-md has no public name, nor one on an `internal` surface as `eess.internal` is, for "a document of this corpus by its path".
`arch_rules.py` (`py/eess-crossvalidate-stands-on-what-it-binds`) allows any module of `eess_md`, and nothing in Python reads
names as `check:family` does for TypeScript. In this repository a change there is red in
`test_a_function_is_handed_each_document_whole_and_each_line_once`.

## Fix

Not built. A door on eess-md's public or internal surface (a document of a corpus by its path, as its record), which
eess-crossvalidate imports; or an upper bound on `eess-md`. With it, the range of `eess` that eess-crossvalidate asks for is
raised to the one that has `Reader.takes` and `preset(plan=)`.

## Verification

- [ ] eess-crossvalidate imports nothing of eess-md whose name begins with an underscore, held by a rule of `arch_rules.py`.
