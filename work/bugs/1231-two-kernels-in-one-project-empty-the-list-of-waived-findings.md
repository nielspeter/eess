# Bug 1231: two kernels in one project empty the list of waived findings, and nothing says so

## Status

- **State:** Draft
- **Severity:** Low — every verdict stays right: a finding that nothing waives is red as before. What is lost is the list of what
  was waived, in the text and in `commentSuppressed` of the JSON, and it is lost in silence.
- **Origin:** met · 2026-12-30, the trial of the release after v1.2.0 on a copy of an adopter's workspace
- **Reported:** 2026-12-30

## Symptom

A project of pnpm's has eess-ts and eess-crossvalidate, both of the release tagged v1.2.0. `pnpm add -D` of a newer eess-ts, also with
`@nielspeter/eess-crossvalidate@latest` beside it, leaves eess-crossvalidate on the kernel of the lock file and gives eess-ts the
new one. A run over a rule with a waiver comment then judges as before, and its list of waived findings is empty. With one kernel
the list is there. The same happens between eess-ts 1.2.0 and 1.3.0, so it is not of the coming release.

npm gave one kernel in the same trial.

## Root cause

Not looked into. The kernel keeps what a run waived in its own module, and each copy has its own
([bug 0528](./0528-a-dialects-patch-release-can-move-its-kernel-range.md) names two registries of that kind, and saw no loss).
RELEASING.md says that two copies split the kernel's state, and keeps the peer floors at the shipped versions for that reason.

## Fix

Not built. To weigh: that a kernel which finds another copy of itself in the process says so, once, with what to run
(`pnpm update --latest '@nielspeter/*'`, or `pnpm dedupe`); or that the state lives where all copies find it, as the registry of
[ADR-024](../../adr/024-a-claimed-files-waivers-are-read-from-its-registered-text.md) does.

## Verification

- [ ] Red test written first: two copies of the kernel in one project, and a waiver whose finding is missing from the list.

Deferred: none
