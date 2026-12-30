# Bug 1263: `doctor` says nothing of a ban that forbids nothing

## Status

- **State:** Fixed — 2026-12-30, on `doctor-names-a-dead-target`: `doctor` and `diagnose()` have a finding for each glob in `notImportFrom()` and `onlyHaveTypeImportsFrom()` that nothing meets.
- **Severity:** Medium. `doctor` "reports each rule that cannot enforce anything", and passed one that cannot. That `check` passes it too is the larger half, and is [plan 1249](../../plans/1249-a-dead-target-is-a-finding.md)'s, for a `major`.
- **Origin:** self-found, [spike 1206](../../spikes/1206-a-target-that-names-nothing.md); recorded when piece 6 of [plan 1248](../../plans/completed/1248-expect-missing-names-a-glob-and-a-layer.md) changed the answers that were recorded of it.
- **Reported:** 2026-12-30 · **Fixed:** 2026-12-30

## Symptom

As it was in 1.4.0 and before. The folder is `src/infra`, and the rule is misspelt:

```ts
export default [modules(p).should().notImportFrom('src/infar/**')]
```

```
$ eess-ts doctor arch.rules.ts
No rules that cannot enforce anything.
```

A dead glob in the selector of the same rule was told. The recorded cases have it too: `notImportFrom('**/nothing/**')` stands there as the rule that is healthy.

## Root cause

`GlobPosition::is_fault` in the kernel calls a condition's glob that matches nothing an answer and no fault. That is right for `onlyImportFrom()`, which is red then. A ban on nothing is green for good. [ADR-018](../../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) rule 3 reverses it for the two bans.

## Fix

Each glob is asked of the project's files, its imports, its packages and the disk, `native/crates/eess-ts-native/src/eval/targets.rs`. The finding names what is close, tries what it offers, and says how to declare a target that is meant to be missing. The plan has the order of the grounds and what is not asked.

## Verification

- [x] The public doors: `packages/ts/tests/doctor-names-a-dead-target.test.ts`.
- [x] Each ground by itself, the words of the finding, and a walk of the disk that gave up: `native/crates/eess-ts-native/src/eval/targets/tests.rs`, each branch broken in turn.
- [x] The recorded answers that changed are pinned as decided, by this record: twelve of `doctor` in `native/conformance/cases/eess-ts-cli-commands/decided.json`, two of `diagnose()` in `native/conformance/cases/queries/eess-ts/decided.json`, and the scenario of the commands that end a run in `native/conformance/cases/host/decided.json`.

Deferred: none
