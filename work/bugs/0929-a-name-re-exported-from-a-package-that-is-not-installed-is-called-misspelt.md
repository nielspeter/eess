# Bug 0929: a name re-exported from a package that is not installed is called misspelt

## Status

- **State:** Draft
- **Severity:** Medium — a red that is right to be red, with advice that is wrong: the name is spelt right, and a package is missing.
- **Origin:** self-found · the adopter's review of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 42
- **Reported:** 2026-12-23
- **Scope:** eess-py, `native/crates/eess-py-native` (`bindings.rs`), and the evaluator beside it.

## Symptom

`app/a.py`: `from gone import ROUND`; `app/b.py`: `from app.a import ROUND`; nothing holds `gone`. Measured on 2026-12-23, any import
rule over `app/b.py`:

```
what `from app.a import ROUND` imports is not known: `app.a` is `app/a.py`, which binds no `ROUND` that can be read
Fix: Correct the name, or import it from the module that defines it. No waiver applies to this.
```

Neither helps. What settles it is to install the package `gone` comes from. Seen on freqtrade, whose `ccxt` was not installed.

## Root cause

An import of what no finder finds binds nothing (bug [0791](./fixed/0791-a-name-a-star-import-gives-only-by-an-import-that-fails-is-read-as-bound.md)), so
the module is said to bind no such name, and that it would bind it where the package is there is not said.

## Fix

Not built. The cause says which import would have given the name, and that nothing holds its module: "`app/a.py` takes it from `gone`,
which is neither a module of the project nor installed", with the remedy that such a module has everywhere else.

## Verification

- [ ] Red test written first: the finding's words, and its remedy followed (a `gone` that has the name, installed) clears it.
