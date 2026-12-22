# Bug 0890: a result of `violations()` that nothing reads passes

## Status

- **State:** Draft
- **Severity:** High — a false green: the rule is judged, finds its violation, and the test passes.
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

It is [bug 0873](./fixed/0873-eess-py-says-nothing-of-a-rule-never-judged.md)'s by another door. What is left to nothing is the findings, not the rule.

## Fix

Not built. `packages/py/src/eess_py/_written.py` lists these calls already, as it lists every call of a method whose value nothing takes, so
one question at the end of `violations()` tells of both; the review ran it. It is to be asked after the rule is judged, so that
`with pytest.raises(Refused): rule.violations()` stays right. Its words name `.check()`, or `assert not rule.violations()`.

## Verification

- [ ] Red test written first: both forms, on the author's line, and the remedy its error names judges the rule.
- [ ] Nothing is said of `violations()` in a `pytest.raises` block that it raises in.
