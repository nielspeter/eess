# Bug 0920: a waiver inside `adrEnforcement` is told to nobody

## Status

- **State:** Draft
- **Severity:** Medium — the verdict is right, but an exemption reads as a pass. A comment that waives one of the preset's
  findings is not in the run's count, and a region that is never closed waives nothing and says nothing. Both were said before
  1.0.0.
- **Origin:** self-found · [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 82, the presets of
  eess-md in Python
- **Reported:** 2026-12-23

## Symptom

A record of a decision whose table has a tier that is none, in a region that waives it. The rule file calls the preset and has
one rule beside it:

| `eess-ts check`                          | eess 8595143 (before the native engine)                                                                                                  | 1.0.4          |
| ---------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------- | -------------- |
| the region closed, so the finding waived | passes, and says `1 finding suppressed by inline // eess-exclude comments. They are exemptions, not passes: - adr/valid-tiers in …/1.md` | passes         |
| the region never closed                  | fails, and says `eess-exclude-start without matching end for rule 'adr/valid-tiers'`                                                     | fails, no more |

The same from Python, whose presets are judged by the same engine.

## Reproduction

```md
# 1

<!-- eess-exclude-start adr/valid-tiers: later -->

## Enforcement

| Clause | Tier | Mechanism | Status |
| ------ | ---- | --------- | ------ |
| **1**  | 9    | nothing   | gated  |

<!-- eess-exclude-end -->
```

```ts
import { corpus, docs } from '@nielspeter/eess-md'
import { adrEnforcement } from '@nielspeter/eess-md/rules/adr'

const c = corpus({ roots: ['adr/**'] })
adrEnforcement(c, { dir: 'adr/**' })
export default [docs(c).should().haveTitle().rule({ id: 't/title' })]
```

## Root cause

The rules of a preset are filtered inside eess-md's engine (`violations()`, `native/crates/eess-md-native/src/builder.rs`), in a
session made for it and dropped with what the filters wrote and removed. `judge_adr` (`judge.rs`) then answers
`suppressed: Vec::new()`. The hosts are ready for it: Node records what the answer's `suppressions` say, and so does Python
(`eess._engine.finished`). `honestyAtClose` hands its own on (`ledger_findings.rs`), but its rules have no id, so no comment
waives one. A rule that is no preset's is not affected: the kernel's `terminal` filters it.

## Fix

Not built. `violations()` hands back what its filters wrote and removed, and `adrEnforcement`'s answer says both, in the order
its rules ran.

## Verification

- [ ] `eess-ts check` counts the waiver of the first row and says the notice of the second; red before the fix.
- [ ] The same with `eess check` (`packages/md/python/tests/test_md_judged.py`).
- [ ] eess-md's recorded cases unchanged, but for those that hold what the preset wrote.
