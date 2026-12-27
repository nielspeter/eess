# Bug 0691: a decided answer cannot cite this repository's records, so a chosen difference stays unpinned

## Status

- **State:** Draft — found 2026-12-12 on the branch `eess-py`; one py case set waits on it.
- **Severity:** Medium — a difference eess chose sits in a `known-differences.json`, where any answer
  that differs from the oracle passes, so a change of the chosen answer is not caught by the case runner.
- **Origin:** self-found · the architecture and testing reviews of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s section A (2026-12-12).
- **Reported:** 2026-12-12

## Symptom

The nesting case `limit-after-too-complex-line.py` is a difference eess-py chose: a CPython tokenizer
limit after a line nested past the depth guard is the limit's syntax error, where CPython stops at that
line as too complex. It belongs in a `decided.json`, pinned to eess-py's answer. It sits in
`native/conformance/cases/py-parse/nesting/known-differences.json` instead, which accepts any answer
that differs from CPython's. eess-py's answer is pinned only by a test at the public entry
(`native/crates/eess-py-native/tests/parse.rs`).

## Reproduction

A `decided.json` beside the nesting cases whose pin cites [spike 0687](../spikes/0687-how-eess-py-survives-deeply-nested-python.md), as its `record`, is refused:
`native/conformance/replay/decided.rs` (`record_problem`) accepts only `finding NNNN`, a lab record, resolved against `work/findings` or `native/conformance/lab-records.json`.

## Root cause

The decided answers were built in the lab, where every record was a finding. Since the cutover,
CLAUDE.md says new work under `native/` cites this repository's records (bugs, spikes, plans), and
`decided.rs` was not taught to resolve them.

## Fix

Teach `decided.rs` to resolve `bug NNNN`, `spike NNNN` and `plan NNNN` against `work/` as it resolves
lab findings, with the same refusal of a record closed as fixed. It is shared by every engine's case
runner, so it is its own change, not part of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md); then move `limit-after-too-complex-line` to a
`decided.json`.

## Verification

- [ ] A pin citing an eess record is accepted, and one citing a missing record refused.
- [ ] `limit-after-too-complex-line.py` pinned in `decided.json`, its known entries removed.

Deferred: none.
