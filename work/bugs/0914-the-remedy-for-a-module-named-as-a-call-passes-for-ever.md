# Bug 0914: the remedy for a module named as a call passes for ever

## Status

- **State:** Draft
- **Severity:** Medium — a false green, reached by following the finding's own `Fix:` line; the finding itself is right.
- **Origin:** self-found · the review of the filter `call()` ([plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), task 105), its finding 9
- **Reported:** 2026-12-23
- **Scope:** eess-py: `not_call`, `call` and `have_decorator` of a module's name.

## Symptom

`calls(p).should().not_call("subprocess")` over a file that calls `subprocess.run` is red, rightly: "`subprocess` is a module, which nothing
calls; name what it defines (`subprocess.…`)". Then:

```
Fix: Correct the name; where no environment is meant to hold it, declare it with .expect_missing('subprocess').
```

The module is there. With `.expect_missing("subprocess")` written all the same, the rule passes (measured through `check()`, 2026-12-23), and
goes on passing: a name declared missing expires once it names something, and a module never names a function.

## Root cause

`fault` in `native/crates/eess-py-native/src/defined.rs` gives every name that names nothing (`Is::Nowhere`) one remedy, whatever the
reason, and is silent for each of them that is declared missing.

## Fix

Not built. That a name is a module's is an answer of its own: its remedy is to name what the module defines, and `.expect_missing()` of it is
a finding, as it is for a name that is there.

## Verification

- [ ] Red test written first: `not_call("subprocess").expect_missing("subprocess")` is red, and the finding without it does not offer it.
- [ ] The advice followed, `not_call("subprocess.run")`, is red on the call's line.
- [ ] `.expect_missing()` is still offered for a name of a module that is not installed, and still taken.
