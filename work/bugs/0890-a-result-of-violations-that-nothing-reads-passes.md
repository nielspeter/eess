# Bug 0890: a result of `violations()` that nothing reads passes

## Status

- **State:** Parked — a check for it was built and measured on 2026-12-22, and it refuses right programs, this repository's own among
  them. **Reopens on:** a way for Python's type checkers to require that a result is used, on by default, or a design that tells the
  two apart by more than the text.
- **Severity:** Medium — a false green, by a terminal that is documented to fail nothing: `violations()` hands its findings back, in every
  dialect. No form the README shows can fall into it. Filed as High.
- **Origin:** self-found · the review of [bug 0873](./fixed/0873-eess-py-says-nothing-of-a-rule-never-judged.md)'s fix, its R1
- **Reported:** 2026-12-22
- **Scope:** eess-py. eess-ts's `violations()` hands its result back in the same way, and was not measured.

## Symptom

`violations()` returns what it found and raises for none of it. Over a rule that has a violation, each of these passes under
pytest (`2 passed`, measured by the review and again on 2026-12-22):

```python
def test_a():
    modules(project(".")).should().not_import(stdlib()).violations()


def test_b():
    found = modules(project(".")).should().not_import(stdlib()).violations()
```

mypy `--strict` and ruff say nothing of the first; ruff's F841 tells of the second. pyright tells of the first only with
`reportUnusedCallResult`, which is off by default.

## Root cause

What is left to nothing is the findings, not the rule, which is judged.

## Fix

None. **Tried and taken out:** `violations()` asks at its end, after it has judged, whether its text leaves the result to nothing
(`packages/py/src/eess_py/_written.py` lists such calls already). It tells of both forms. It also refuses right programs, for to judge a rule is an
effect of its own: it reads the project, it warns, and it raises where eess-py cannot judge. Each of these raised:

- `test_a_projects_rules_share_one_handle` in `packages/py/tests/test_terminals.py`: `one.violations()` and `two.violations()`, and then the question whether they
  shared an engine;
- a test that a rule can be judged at all: `rule.violations()`, which raises where it cannot;
- one of what it warns: `with pytest.warns(ArchWarning): rule.violations()`, or that it warns nothing;
- one of the time it takes, and one that reads the project before a change.

Asking only where there were findings to lose refuses the same ones, for each may stand over a rule that has some. Their text is
the text of the slip.

What an author has instead: `.check()`, `rules_test(RULES)` and `eess check`, which fail by themselves. The README says that
`.violations()` fails nothing.

## Verification

- [ ] Both forms fail on the author's line, and none of the right programs above does.
- [x] The README says it where it says what `.violations()` is.
