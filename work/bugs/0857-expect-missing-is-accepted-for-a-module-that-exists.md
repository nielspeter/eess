# Bug 0857: `.expect_missing()` is accepted for a module that exists, where the rule asks who calls it

## Status

- **State:** Draft — recorded 2026-12-22 from the adopter's review of task 43 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md) (its finding 1); built with task 42
- **Severity:** Medium — a declaration that is false is kept, and the rule that holds it is green over the calls it was written
  for. eess says no lie of its own: since task 43 no `Fix:` offers the declaration there, so its author has to write it unasked.
- **Origin:** self-found · the review of the pull request that built task 43
- **Reported:** 2026-12-22

## Symptom

`orders.db` is a module of the project, and the rule names it where a function is asked for:

```python
calls(p).should().not_call("orders.db").expect_missing("orders.db")
```

The run is green. Without the declaration the rule is red, and rightly: "`orders.db` is a module, which nothing calls". With it,
the declaration says that `orders.db` is missing, which it is not. The same declaration of `sqlite3` on
`not_import(modules_named("sqlite3"))` is refused: it "has expired".

A declaration of a name of the project's own that is really gone stays right: a ban may outlive the function it bans.

## Reproduction

The recorded rule "a module that nothing calls" of the set `remedies`
(`native/conformance/cases/py-rules/remedies/rules.json`), with `.expect_missing("orders.db")`.

## Root cause

`defined::is_there` answers a module that is asked for as called with `Is::Nowhere`, the answer of a name that nothing holds, and
`fault` lets a declaration through for each of those.

## Fix

A module that is there is there: a declaration that it is missing has expired, whichever step asks for the name. And a name that
the declaration keeps green while its module holds others (`orders.db.conect`) is said among what was not checked, beside the
declarations a run rests on (task 42).

## Verification

- [ ] Red first: the rule above is green; after, `.expect_missing("orders.db")` "has expired".
- [ ] A declared name of a function that the module does not define is green, and the run says that it rests on it.

Deferred: none
