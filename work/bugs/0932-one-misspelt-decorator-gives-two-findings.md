# Bug 0932: one misspelt decorator gives two findings

## Status

- **State:** Draft
- **Severity:** Low — the rule is red, and both findings say to correct the name; the second adds a way out that is wrong for it.
- **Origin:** self-found · the adopter's review of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 42
- **Reported:** 2026-12-23
- **Scope:** eess-py, `judge.rs`, and the evaluator beside it.

## Symptom

`app/a.py` defines `registered`. Measured on 2026-12-23, `functions(p).that().have_decorator("app.a.registerd").should().have_type_hints()`:

```
this rule's target have_decorator("app.a.registerd") names nothing: `app.a` binds no `registerd`
Fix: Correct the name: `app.a` has `registered` and `f`.
none of the 2 functions in the 2 Python files read is decorated with `app.a.registerd`, so this rule checked nothing
Fix: If that is how it should be, add .expect_empty(). If not, correct the name.
```

`.expect_empty()` settles the second and leaves the first.

The filter `call()`, merged since, does the same: the recorded rule `calls(p).that().call("os.gettenv")` has both findings.

## Root cause

That a rule examined nothing is said wherever no cause of the rule's own explains it (bug
[0858](./fixed/0858-a-rule-that-examined-nothing-is-told-in-words-no-python-author-has.md)). A glob that matches no file is such a cause,
and a filter's name that names nothing is none.

## Fix

Not built. A finding that a filter's name names nothing is why the rule examined nothing, and is said alone, as a dead glob's is. The
evaluator's `checked nothing` changes with it, so the sets that hold such a rule are recorded again.

## Verification

- [ ] Red test written first: one finding for the rule above, and two where another filter is what kept nothing.
