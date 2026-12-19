# Bug 0842: an import of what a found module lacks is read as binding

## Status

- **State:** Draft
- **Severity:** High — a false green, of the class of
  [bug 0791](./fixed/0791-a-name-a-star-import-gives-only-by-an-import-that-fails-is-read-as-bound.md): a package binds a name only by
  an import that raises, and `from pkg import name` is read as taking that binding. That record left the found module out of its scope;
  no record held it.
- **Origin:** self-found · the re-check of the later commits of pull request #395, 2026-12-19
- **Reported:** 2026-12-19

## Symptom

Each `__init__` is a package `pX` of a root `known/src`, imported as `from pX import util` by `known/src/takes_pX.py`, under
`onlyImport(files("src/pX/__init__.py"))`:

```python
# f_lacks_found/__init__.py   (provider.py defines util, and no missing)
try:
    from provider import missing as util
except ImportError:
    pass
```

```python
# e_lacks_declined/__init__.py   (widened calls extend_path: widened.util is declined)
try:
    from widened import util
except ImportError:
    pass
```

```python
# m_stdpkg/__init__.py   (xml.nothere is read as the standard library's by its name)
try:
    from xml.nothere import util
except ImportError:
    pass
```

Python 3.13 and 3.15 raise `ImportError` on each `from pX import util`. The engine and the evaluator are green on each, and agree;
Python's own run of the import (`ran_as_found`) stops the evaluator on each.

## Reproduction

The fixture above, in a set in the form of `native/conformance/cases/py-rules/cycles`, recorded with
`python3 -I native/conformance/record/py/rules.py <set> python3.13`.

## Root cause

Not looked into beyond where it is. `Modules::by_its_imports` (`native/crates/eess-py-native/src/bindings.rs`) reads an import as binding
the name for certain unless the module it is written from is found by no finder or is declined; here that module is found (`provider`,
`widened`) or read as the standard library's (`xml.nothere`, `Found::Stdlib`), and the name it takes is what it lacks (`missing`), a
submodule that is declined (`widened.util`), or a module the standard library does not have. [Bug 0791](./fixed/0791-a-name-a-star-import-gives-only-by-an-import-that-fails-is-read-as-bound.md)'s own principle (a module that
may not be found binds the name or raises, which is not known) applies to the declined submodule; the other two raise for certain.

## Fix

Not designed: one fix for the three, or the standard library's by its name split off. Part of the fix is the random generator: it makes
no import, under `try`, of a name a found module lacks or of a declined submodule, so CI cannot see this. It must make each shape.

## Verification

- [ ] Red test written first, by Python
- [ ] The random generator makes each shape above
