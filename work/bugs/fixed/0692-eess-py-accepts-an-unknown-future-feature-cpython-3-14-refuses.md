# Bug 0692: eess-py accepts an unknown `__future__` feature that CPython 3.14 refuses

## Status

- **State:** Draft — reproduced 2026-12-12 on the branch `eess-py`; not built, owned by
  [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 7.
- **Severity:** Low — eess-py judges a file CPython 3.14 refuses to parse; the project fails wherever
  Python 3.14 loads it.
- **Origin:** self-found · the architecture review of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s tasks 11–12 (2026-12-12), which noted
  that the eess-py spike's check of future features was not carried into the build.
- **Reported:** 2026-12-12

## Symptom

`from __future__ import nope` at the head of a module is valid to `ast.parse` on CPython 3.12.15 and
3.13.16, and a `SyntaxError` on 3.14.4: `future feature nope is not defined` at 1:24;
`from __future__ import braces` gives `not a chance`. A future import after another statement is valid
on all three. eess-py-native parses each as valid on every version.

## Reproduction

`eess_py_native::parse("from __future__ import nope\n", PyVersion::Py314)` gives
`Parse::Module { statements: 1 }`.

## Root cause

Ruff's parser leaves future features to its semantic checker, which eess-py does not run. The spike
checked them for 3.14 only; the build ported the facts and not the check. Whether a feature is known
depends on the version that reads the file, which is task 7's grammar of each version.

## Fix

In task 7: a module's leading future imports (after an optional docstring) checked against the
features of the version that reads it, with CPython's message and place, recorded as parse cases on
3.12, 3.13 and 3.14.

The design is [spike 0861](../spikes/0861-what-eess-py-needs-to-refuse-what-each-cpython-refuses.md)'s: Ruff's own checker, already vendored, over
eess-py's scopes.

## Verification

- [ ] Parse cases for an unknown feature, `braces`, and a future import after another statement, on
      each version, answered as CPython answers.

Deferred: none.
