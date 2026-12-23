# Bug 0991: a timer left by one rule file moves a later rule file that awaits, and the run passes

## Status

- **State:** Draft — reproduced by the second review of pull request #443 on its build (bce75c78), 2026-12-23;
  no red test, not fixed.
- **Severity:** High — **false green**: `eess-ts check timer.rules.ts tla.rules.ts` exits 0 over a folder
  whose code breaks the rule. Rare: it needs a rule file that moves the process from a callback it did not wait
  for, and a later rule file with a top-level `await` before its relative path.
- **Origin:** the second enforcement review of pull request #443
  ([bug 0971](./fixed/0971-a-rule-answers-for-another-folder-after-the-process-changes-folder.md)), its T1.
- **Reported:** 2026-12-23

## Symptom

Folders `a` (`src/x.ts` calls `eval`) and `b` (clean), every rule file in both, each run started in `a`:

| run in `a`                                     | result                                                       |
| ---------------------------------------------- | ------------------------------------------------------------ |
| `eess-ts check tla.rules.ts`                   | 1 violation, exit 1                                          |
| `eess-ts check timer.rules.ts tla.rules.ts`    | `✓ eess-ts — 2 rules across 2 files · 0 failing`, **exit 0** |
| `eess-ts check interval.rules.ts tla.rules.ts` | the same, **exit 0**                                         |

Without the `await` the same timers do not get through: `timer.rules.ts`, an unawaited `.then`, and
`interval.rules.ts`, each followed by a rule file with no top-level `await`, gave 1 violation, exit 1.

## Reproduction

The reviewer's three files:

- `timer.rules.ts`: `setTimeout(() => process.chdir('../b'), 0)` (the same with `setImmediate`) beside a rule
  that passes;
- `interval.rules.ts`: a `setInterval` that does the same, with `.unref()`;
- `tla.rules.ts`:

```ts
import { project, functions, call } from '@nielspeter/eess-ts'
await new Promise((r) => setTimeout(r, 30))
export default [functions(project('tsconfig.json')).should().notContain(call('eval'))]
```

## Root cause

The command line stands in the folder the run began in before a rule file's import begins
(`packages/core/src/cli-config.ts:295`, called at `packages/ts/src/cli/load-rules.ts:41`). A rule file whose
module body awaits gives the event loop back, and a timer an earlier rule file left then moves the process
before the rest of the body runs: `project('tsconfig.json')` is made in `b`. The working directory is one for
the whole process, so no place to stand cures it.

## Fix

Not built, not decided. The cure the review names: inside a run of the command line, the making calls
(`project()`, `workspace()`, `features()`, `diagram()`, `corpus()`) read the run's folder, not the process's,
for a relative path. That is the rule of
[bug 0971](./fixed/0971-a-rule-answers-for-another-folder-after-the-process-changes-folder.md) with the folder
given by the run where there is one, and it would replace standing in the folder for what the rule files
make. To settle with it: what a rule file that moves the process on purpose then gets, and
[bug 0990](./0990-no-gate-holds-that-a-value-keeps-the-folder-it-was-made-in.md)'s gate, which the same list
of making calls drives. Not tried: a timer that moves the process while a rule is judged across several
requests to the engine; eess-mermaid's command line, whose loader has the same shape.

## Verification

- [ ] Red test written first, through the built command line: the three rows of the table, exit code and
      summary.
- [ ] The same for eess-mermaid's command line.

Deferred: none
