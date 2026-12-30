# Bug 1246: a refusal about a call says "asked of `a call`", as if that were its name

## Status

- **State:** Draft. In no release: it comes with `satisfy()` on `calls`, which is in review as pull request 547 (branch `a-rule-asks-what-a-call-is-given`, at 60e13f53) and not in this branch. Read there, and held by a test of its own (`packages/py/tests/test_calls_by_hand.py` of that branch expects the words, and its CI is green); not run here.
- **Severity:** Low. The refusal is right and names the call's file and line; its words are wrong.
- **Origin:** self-found · the comparison of eess-ts and eess-py, 2026-12-30
- **Reported:** 2026-12-30

## Symptom

A function of the author's that answers a number for the call `subprocess.run(…)` at line 7 of `app/runs.py`:

```
… answered 1 (int), … asked of `a call` (app/runs.py:7), so the rule judged nothing.
```

A name in backticks is a name in the code everywhere else in the report: a refusal about a function says "asked of `read`",
with its place. A finding of the same rule names the call by what it calls, `subprocess.run`.

## Root cause

The record of a call says no name (`Call`, [plan 1069](../plans/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md)), so the
dialect hands the runtime the words "a call" in the place of one (`_of_a_call`, in that branch's `packages/py/src/eess_py/_runtime.py`),
and the runtime writes backticks around whatever stands there (`packages/core/python/src/eess/_functions.py:365`).

## Fix

One of two, both small: the engine sends what the call is written as beside the record, as it names it in a finding; or an element may
be told as described and not named, and the runtime writes it without the backticks: "asked of a call", with its place. The second is needed
in any case for an element that has no name, as an `except` or a comment will be (task 106 of [plan 1062](../plans/1062-eess-py-after-its-first-release.md)).

## Verification

- [ ] The test that expects "asked of `a call`" is changed first, and is red.
- [ ] The same refusal about a function is as it was.

Deferred: none
