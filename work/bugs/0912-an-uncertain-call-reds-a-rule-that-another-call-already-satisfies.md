# Bug 0912: an uncertain call reds a rule that another call already satisfies

## Status

- **State:** Draft
- **Severity:** Medium — a false red that nothing waives; never a false green.
- **Origin:** self-found · the review of the filter `call()` ([plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), task 105), its finding 7
- **Reported:** 2026-12-23
- **Scope:** eess-py, every filter that can answer "not known" (`call`, `have_decorator`, `catch_broadly`) under
  `expect_non_empty()`. The other dialects end a selection through the same kernel, and were not measured.

## Symptom

A rule that says a call must be there holds as soon as one certain call is there, whatever the others are:

```python
import subprocess

if __debug__:
    go = subprocess.run
else:
    go = subprocess.call

go(["a"])
subprocess.run(["a"])
```

`calls(p).that().call("subprocess.run").should().expect_non_empty().check()` examines one call (`examined=1`) and fails all the same:
"whether `go()` calls `subprocess.run` is not known". `.excluding()`, `# eess-exclude` and `.warn()` waive no such finding.

Where `go()` is the only candidate, the finding is right, and a second one beside it is not: it says that the selection is empty, and to
"fix the selection (a glob typo …)".

## Root cause

[ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) clause 4: a cause is reported where the verdict depends on it, and only there. The engine gives the kernel a cause for each subject
that a filter cannot judge, and does not ask what the rule expects of its selection. Under `expect_non_empty()`
with no condition the verdict turns on a cause only while nothing certain is selected.

## Fix

Not built. In `PyRule::collect` (`native/crates/eess-py-native/src/judge.rs`): with no condition and `expect_non_empty()`, the undecided
subjects are said only where none is selected; and where one is said, "the selection is empty" is not. It is to be settled whether the
receipt still counts them (`undecided`).

## Verification

- [ ] Red test written first, through `check()`: the file above passes.
- [ ] With the last line taken out, the one finding is the cause.
- [ ] With a condition beside `expect_non_empty()`, the cause is still said.
