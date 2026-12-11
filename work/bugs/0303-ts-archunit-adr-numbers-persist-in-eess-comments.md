# Bug 0303: ts-archunit's ADR numbers persist in eess comments, and one gate message

## Status

- **State:** Draft — measured by grep and classified by reading each site in
  context; no mechanism.
- **Severity:** Low — comment drift, with one exception that prints:
  `scripts/check-review-harness.mjs:173` tells a reader that the lens it requires is
  ts-archunit's ADR-008/009.
- **Origin:** self-found · correcting one such comment for
  [0233](./fixed/0233-an-exclusion-that-suppresses-every-violation-is-silent.md). Known and
  unrecorded before that: `.claude/skills/review/SKILL.md:72-75` notes the same
  off-by-one "still sits in three persona files and one gate message".
- **Reported:** 2026-09-14

## Symptom

eess ported two ADRs from ts-archunit under new numbers. ts-archunit's ADR-008
(agent-first failure surfaces) is eess's
[ADR-009](../../adr/009-agent-first-failure-surfaces.md); ts-archunit's ADR-009 (a pass is
constructed from evidence) is eess's [ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md).
eess's own [ADR-008](../../adr/008-caller-owns-reporting.md) is caller-owns-reporting.

```sh
grep -rn 'ADR-008' packages/*/src scripts .claude
```

That returns **67** lines. Read in
context:

- **35** use ts-archunit's numbering — they cite ts-archunit's ADR-008 for a false green, a vacuous
  pass, a remedy that must be real, "rule 5", or the agent that does not read warnings;
- **26** mean eess's [ADR-008](../../adr/008-caller-owns-reporting.md) — reporting, emission, `report` modes;
- **6** are ambiguous without a closer reading.

The classification is a reading, not a mechanism.

### The 35

- `packages/core/src/correspondence-core.ts:12`, `packages/core/src/diff-disclosure.ts` line 7 at 8595143,
  `packages/core/src/diff-aware.ts` line 39 at 8595143, `packages/core/src/comment-suppression.ts:14`,
  `packages/core/src/violation.ts` line 312 at 8595143
- `packages/ts/src/core/element-cache.ts` line 28 at 8595143, `packages/ts/src/core/element-cache.ts` line 44 at 8595143,
  `packages/ts/src/core/module-edges.ts` line 257 at 8595143, `packages/ts/src/core/terminal-builder.ts:234`,
  `packages/ts/src/core/terminal-builder.ts:303`, `packages/ts/src/core/terminal-builder.ts:315`,
  `packages/ts/src/core/rule-declaration.ts` line 32 at 8595143 (deleted on the stripped tree, its derivations the engine's), `packages/ts/src/core/rule-builder.ts:254`,
  `packages/ts/src/core/execute-rule.ts` line 166 at 8595143, `packages/ts/src/core/diagnose.ts:153`
- `packages/ts/src/builders/correspondence-builder.ts:36`,
  `packages/ts/src/builders/correspondence-builder.ts:281`,
  `packages/ts/src/builders/slice-rule-builder.ts:30`,
  `packages/ts/src/builders/slice-rule-builder.ts:337`,
  `packages/ts/src/builders/slice-rule-builder.ts` line 386 at 8595143,
  `packages/ts/src/builders/correspondence-findings.ts` line 311 at 8595143,
  `packages/ts/src/builders/slice-discovery-message.ts` line 45 at 8595143
- `packages/ts/src/models/slice.ts` line 177 at 8595143, `packages/ts/src/cli/index.ts:284`,
  `packages/ts/src/graphql/resolver-rule-builder.ts:154`,
  `packages/ts/src/conditions/cross-layer.ts` line 25 at 8595143, `packages/ts/src/conditions/cross-layer.ts` line 187 at 8595143,
  `packages/ts/src/presets/boundaries.ts` line 201 at 8595143, `packages/ts/src/presets/shared.ts:111`,
  `packages/ts/src/helpers/baseline.ts` line 712 at 8595143
- `scripts/check-review-harness.mjs:17`, `scripts/check-review-harness.mjs:173`
- `.claude/agents/reviewer-enforcement.md:8`, `.claude/agents/reviewer-testing.md:26`,
  `.claude/skills/review/SKILL.md:39`

### The 6 ambiguous

`packages/core/src/violation.ts:129`, `packages/md/src/index.ts` line 34 at 8595143 (the file has changed since),
`packages/ts/src/core/glob-diagnosis.ts:14`, `packages/ts/src/core/empty-project-advice.ts` line 35 at 8595143,
`packages/ts/src/helpers/baseline-diagnostics.ts` line 123 at 8595143, `packages/ts/src/presets/shared.ts:175`

### Not measured

- Mentions that cite ts-archunit's ADR-009 by its bare number and mean eess's [ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md).
- Plan numbers carried the same way. `packages/ts/src/core/execute-rule.ts` line 153 at 8595143,
  `:159` and `:219` cite ts-archunit plan 0104 by its bare number, and no such plan exists in `work/` — the only
  0104 is a bug. Likely the same carry-over; not verified.

## Fix

At the native cutover the grep finds 48 lines (73 on stock 8595143); seven listed files are removed
(`element-cache.ts`, `module-edges.ts`, `rule-declaration.ts`, `correspondence-findings.ts`,
`slice-discovery-message.ts`, `empty-project-advice.ts`, `baseline-diagnostics.ts`) and others
reduced to engine calls, so the site list is re-taken on the stripped tree. The gate message
`scripts/check-review-harness.mjs` (about line 173) is unchanged.

One sweep that reads each site, not a find-and-replace — 26 of the 67 are correct.
A guard is possible for the unambiguous shapes (the slash pair and the numbered rule, ts-archunit's ADR-008/009 and ts-archunit's ADR-008 rule N,
since eess's [ADR-008](../../adr/008-caller-owns-reporting.md) has no numbered rules) and not for the rest. One site was
already fixed in the change that filed this: `packages/ts/src/core/execute-rule.ts` line 228 at 8595143.

## Verification

- [ ] the 35 corrected, and the 6 read and dispositioned
- [ ] the gate message at `scripts/check-review-harness.mjs:173` corrected
- [ ] a decision on a guard for the unambiguous shapes
- [ ] `npm run validate` green.

Deferred: none.
