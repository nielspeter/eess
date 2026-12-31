# Bug 1229: py: the roots are derived again for each rule just after a change of `pyproject.toml`

## Status

- **State:** Draft
- **Severity:** Low. A cost and never a verdict: each rule in the two seconds after such a change pays it, and none after them.
- **Origin:** taken out of [plan 1102](../plans/completed/1102-a-young-stamp-is-settled-by-what-the-path-holds.md), as its piece 2, by the review of that plan
- **Reported:** 2026-12-30

## Symptom

Measured 2026-12-30 on eess-py 1.1.3, for each rule that runs within two seconds of a change of `pyproject.toml`: the roots take 5 ms to derive for a project of 200 modules and 60 ms for one of 3,000. After a change of a module they are not derived again.

## Root cause

The Python host derives the roots and the environment, and gives the engine the stamps that it took. A stamp of a path that changed less than two seconds before is not trusted ([bug 0831](./fixed/0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md) kept that on purpose). [Plan 1102](../plans/completed/1102-a-young-stamp-is-settled-by-what-the-path-holds.md) settles such a stamp by a digest of what the path holds, for what the engine reads itself. The host gives none, and by [ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md) part 5 no record is no evidence.

## Fix

Not decided. The `derived` request would take a digest beside each stamp, made by the host as it reads. That changes the request's schema on both sides, so it is worth it only where somebody meets the cost.

## Verification

- [ ] Red test written first.
