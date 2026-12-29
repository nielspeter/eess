# Bug 1179: a project held over a reset is judged as it was when its ts-morph project was read

## Status

- **State:** Draft. Reproduced through `check --watch` on eess-ts 1.2.0 as published; the same on the branch that mends [bug 1172](./fixed/1172-a-reset-keeps-typescripts-program-so-types-are-judged-from-before-the-edit.md). No red test is written.
- **Severity:** High where it is met, and narrow. **A false green, in released code**, for a project whose `_project` a rule file's helper module reads, or which a test suite holds over `resetProjectCache()`.
- **Origin:** the review of [bug 1172](./fixed/1172-a-reset-keeps-typescripts-program-so-types-are-judged-from-before-the-edit.md) (pull request #537), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

```js
// helper.mjs
import { project } from '@nielspeter/eess-ts'
export const p = project('tsconfig.json')
export const files = p._project.getSourceFiles().length
// arch.rules.mjs
import { call, modules } from '@nielspeter/eess-ts'
import { p } from './helper.mjs'
export default [modules(p).should().notContain(call('eval')).rule({ id: 'no-eval' })]
```

`npx eess-ts check arch.rules.mjs --watch` is started, and a call of `eval` is saved into `src/a.ts` while it watches:

| run                             | eess-ts 1.2.0                        |
| ------------------------------- | ------------------------------------ |
| the watch, after the edit       | `✓ 1 rule across 1 file · 0 failing` |
| the same command, started again | 1 violation                          |

Not types alone, as in [bug 1172](./fixed/1172-a-reset-keeps-typescripts-program-so-types-are-judged-from-before-the-edit.md): the call itself is not found.

**What is right, tried on the same version:** a helper that only makes and exports the project, since the engine then reads the files from the disk; and a project the rule file makes itself, `_project` read
or not, since each run makes it anew. With a project held, `refreshFromFileSystemSync()` on the edited file and then the reset gives the right answer.

## Root cause

A watch loads the rule file anew for each run, and Node keeps the modules it imports. So `p` is the first run's.

A caller who reads `_project` has the ts-morph project in hand and may change it (`createSourceFile`, `addStatements`), and rules are to judge what it holds then. So from that read
on the engine is sent the texts of that project, and reads nothing from the disk (`callerHeld`, `packages/ts/src/core/project.ts`; `heldPlan`, `packages/ts/src/native-collect.ts`).
A reset lets the caches go and not a project the caller holds.

## What a mend would take

**To judge such a project anew without a word would be wrong:** the caller's own changes would be lost, and the reset is what the documentation names to call after making them.

**To refuse is possible, and is the smaller mend.** ts-morph tells the caller's changes from the disk's. Of a file loaded from the disk, tried with ts-morph 27.0.2:

| the file                           | `isSaved()` | its text on disk is the project's |
| ---------------------------------- | ----------- | --------------------------------- |
| edited on disk, not in the project | `true`      | **no**                            |
| changed in the project             | `false`     | no                                |
| made in the project                | `false`     | there is none                     |
| changed in the project and saved   | `true`      | yes                               |

Only the first is out of date, and nobody meant it. So after a reset, a held project with such a file is a configuration finding: it names the file, and says to make the project in the rule file
or after the reset, or to call `refreshFromFileSystemSync()` on it. That is loud where today it is an old answer, and leaves who changes the project alone.

- **What it costs:** each file of a held project is read, or its stamp judged (`DiskRead`), once after each reset.
- **What it does not see:** a file that is new on disk, which the held project lacks. It cannot be told from one the caller took out (`removeSourceFile`). A list of the tsconfig's files as
  they were at the read would tell the two apart.
- **No new reason of [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5 is needed:** the host knows it before it asks the engine.

## Verification

- [ ] Red test written first, through the command: the helper module above.
- [ ] A project changed in memory and reset is judged as it was changed, as today.

Deferred: none
