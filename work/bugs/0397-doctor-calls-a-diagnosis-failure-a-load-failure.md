# Bug 0397: `doctor` calls a diagnosis failure a load failure

## Status

- **State:** Draft — reproduced 2026-10-07 against this repo's build at `b1335f5`, with [bug 0396](./0396-doctor-assumes-every-rule-has-a-ts-morph-project.md)'s
  rule file. No red test yet.
- **Severity:** Medium — a false cause ([ADR-009](../../adr/009-agent-first-failure-surfaces.md) rule 2). `doctor` says a rule file "could not be
  loaded" when it loaded and `check` ran it. The reader goes looking for an import or module-format
  problem that does not exist.
- **Origin:** inbound · the same report as [bug 0396](./0396-doctor-assumes-every-rule-has-a-ts-morph-project.md), confirmed here.
- **Reported:** 2026-10-07

## Symptom

```
Error: corpus.rules.ts could not be loaded (project.getSourceFiles is not a function), so none of it could be diagnosed.
```

`eess-ts check corpus.rules.ts` loads and runs the same file.

## Reproduction

[Bug 0396](./0396-doctor-assumes-every-rule-has-a-ts-morph-project.md)'s command. Once 0396 is fixed this record has no known trigger, so its red test needs a
rule whose diagnosis throws on purpose; it closes on its own, not with 0396.

## Root cause

At the native cutover the load try still wraps diagnose(): packages/ts/src/cli/commands/doctor.ts
(about lines 47-56) pushes `threw` for any throw from loadRuleFiles or diagnose(loaded), and the
kernel reports both as a load failure; 0396's case no longer reaches it the stock way. The fix
splits the try there.

`doctor`'s per-file `try` wraps both loading the file and diagnosing it
(`packages/ts/src/cli/commands/doctor.ts` lines 127-131 at 8595143):

```ts
const loaded = await loadRuleFiles([file])
rules.push(...loaded)
findings.push(...diagnose(loaded).map((f) => ({ ...f, ruleFile: file })))
```

The `catch` reports every error as a load failure, including one thrown by `diagnose()` after the
load succeeded. Reasoned, not measured: the `catch` also records it in `loadFailures`, so a
`--format json` consumer would get the same wrong cause. Today that output is never written:
`doctor spec.rules.ts --format json` prints nothing to stdout, because [bug 0396](./0396-doctor-assumes-every-rule-has-a-ts-morph-project.md)'s uncaught throw
(`packages/ts/src/cli/commands/doctor.ts` line 202 at 8595143) comes first.

## Fix

Not designed. A throw from `diagnose()` is reported as a diagnosis failure of a loaded file, and a
load failure keeps its current message.

## Verification

- [ ] Red test written first: a rule file that loads but whose diagnosis throws is not reported as
      "could not be loaded", in either output format
- [ ] `npm run validate` green.

Deferred: none.
