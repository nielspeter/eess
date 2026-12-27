# Bug 0692: eess-py accepts an unknown `__future__` feature that CPython 3.14 refuses

## Status

- **State:** Fixed — 2026-12-22, on the branch `eess-py-parser-compile`: a module's `__future__` imports are read as CPython's
  `future.c` reads them, on every version.
- **Severity:** Low — eess-py judges a file CPython 3.14 refuses to parse; the project fails wherever
  Python 3.14 loads it.
- **Origin:** self-found · the architecture review of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s tasks 11–12 (2026-12-12), which noted
  that the eess-py spike's check of future features was not carried into the build.
- **Reported:** 2026-12-12 · **Fixed:** 2026-12-22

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

In [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 7, part (b) (`src/scopes/refusals.rs`, `futures`): a module's leading
future imports, after a docstring, are read against the features CPython knows, before anything else that is refused after the parse; one further on is refused where the walk of the
scopes meets it. CPython 3.12 and 3.13 refuse all of these too, when they compile the file: `ast.parse` alone read them. 3.12 also takes `from .__future__ import x` for Python's own, and so does eess-py
there. A `lazy` one is the parser's error on 3.15 (`src/checks.rs`). The one walk that reads the scopes takes `annotations` from the same reading.

## Verification

- [x] Parse cases for an unknown feature, `braces`, and a future import after another statement, on
      each version, answered as CPython answers: the `import-future-…` pairs of `py-parse/compile`, each beside its nearest form that runs.

Deferred: none.
