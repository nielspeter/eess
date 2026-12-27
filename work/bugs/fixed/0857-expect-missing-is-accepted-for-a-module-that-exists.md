# Bug 0857: `.expect_missing()` is accepted for a module that exists, where the rule asks who calls it

## Status

- **State:** Fixed — 2026-12-22, by task 42 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), on the branch `eess-py-report`. From the adopter's review of task 43 (its finding 1).
- **Severity:** Medium — a declaration that is false is kept, and the rule that holds it is green over the calls it was written
  for. eess says no lie of its own: since task 43 no `Fix:` offers the declaration there, so its author has to write it unasked.
- **Origin:** self-found · the review of the pull request that built task 43
- **Reported:** 2026-12-22 · **Fixed:** 2026-12-22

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

- [x] Red first: the rule above was green, on the engine and the evaluator of task 43. Now "this rule's
      .expect_missing("orders.db") has expired: `orders.db` is the module `orders.db`": the recorded rule "a module that nothing calls, declared missing" of the set `remedies`,
      whose remedy names a function of the module in its place.
- [x] A declared name of a function that the module does not define is green, and the run says so beside its verdict: "not checked
      of the names a rule asks for: whether `app.db.conect` is meant, which the rule declares missing from `app.db`"
      (`native/crates/eess-py-native/tests/rests.rs`). A name of a package that anyone may add a module to is not said, for nothing
      shows that it is misspelt.

Deferred: none
