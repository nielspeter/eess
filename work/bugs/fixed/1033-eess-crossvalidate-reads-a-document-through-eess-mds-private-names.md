# Bug 1033: eess-crossvalidate in Python reads a document through eess-md's private names

## Status

- **State:** Fixed — 2026-12-27: eess-md has a door for what a dialect that binds it is built on (`eess_md.internal`), and
  eess-crossvalidate imports through it; a rule of `arch_rules.py` holds it.
- **Severity:** Low. Nothing is wrong today, and a break would be loud (`import eess_crossvalidate` fails). Owed before the first release to PyPI.
- **Origin:** review · the enforcement review of pull request 456 (task 120 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)), its small 3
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

`packages/md/python/src/eess_md/internal.py`: eess-md's part of what `eess.internal` is for the kernel, a published and
versioned surface, with the two names eess-crossvalidate needs: `element`, a document of a corpus as its record, and `SPELLING`.
`eess_crossvalidate._runtime` imports those and nothing else of eess-md beside its public names.

**The ranges are the release's to raise, and it does:** eess-crossvalidate's ranges of `eess` and of `eess-md` are written from
`packages/crossvalidate/package.json`'s peer floors, which the release's version step raises to the versions it ships
(`scripts/raise-peer-floors.mjs`, then `scripts/write-python-versions.mjs`), so the first wheel on PyPI asks for the `eess-md`
that has this door and the `eess` that has `Reader.takes` and `preset(plan=)`. No upper bound was added.

## Verification

- [x] eess-crossvalidate imports nothing of eess-md whose name begins with an underscore, held by a rule of `arch_rules.py`:
      `py/eess-crossvalidate-reads-eess-md-by-its-doors`, which names eess-md's three private modules (a rule of eess-py names
      modules, not a pattern of names, so a fourth is added to it when eess-md gains one). Red first, on the imports as they were:
      two findings, `eess_md._runtime` and `eess_md._steps`, at the lines that imported them; green with the door. Held by
      `test_a_private_module_of_eess_md_imported_by_eess_crossvalidate_fails_it` (`packages/py/tests/test_arch_rules.py`), which
      plants such an import in a copy and reads the finding.

Deferred: none
