# Bug 0705: a project's getSourceFiles() reads the project again on every call

## Status

- **State:** Draft — designed by [spike 0714](../spikes/0714-what-a-projects-file-list-depends-on-and-what-checking-it-costs.md) (2026-12-14): a fingerprint of every path the
  read touched, checked per call; built after [bug 0716](./0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md), which it needs.
- **Severity:** Medium — each call costs as much as reading the project: 171 to 178 ms for this
  repository's `packages/ts` where eess-ts 0.16.0 took 0.4 to 1.3 ms; a caller that asks per test or
  per rule pays it each time.
- **Origin:** self-found · [spike 0702](../spikes/0702-what-a-function-called-outside-a-rule-costs.md), cause 3.
- **Reported:** 2026-12-14

## Symptom

`project('packages/ts/tsconfig.json').getSourceFiles()`, four calls on one project (770 files): 178.3,
177.0, 174.5 and 171.4 ms on this branch; 1.3, 0.7, 0.5 and 0.4 ms on 0.16.0. A CPU profile puts all of
it in the engine (`judgedOn`, 699 of 740 ms).

It also lists differently: a file added to the project's folder after `project()` is listed by the
next call on this branch, and not on 0.16.0, whose project was read once.

## Reproduction

```js
import { project } from '@nielspeter/eess-ts'
const p = project('packages/ts/tsconfig.json')
for (const i of [1, 2, 3, 4]) {
  const t = process.hrtime.bigint()
  const files = p.getSourceFiles()
  console.log(files.length, Number(process.hrtime.bigint() - t) / 1e6, 'ms')
}
```

## Root cause

`getSourceFiles()` asks the engine `{"projectFiles": project}` on every call
(`packages/ts/src/native-collect.ts:2344`). For a project the link does not keep, the engine reads it,
lists its files and drops the read (`Link::listed`, `native/crates/eess-ts-native/src/serve.rs:572`),
on purpose: a rule file that asks only for its files should not hold the whole read to the end of its
run (finding 6026). Nothing keeps the list itself, so the next call reads the project again.

## Fix

**Tried and withdrawn (2026-12-14).** Keeping the list in the record the host keeps per project
(`OutsideViews`), until `resetProjectCache()`, made a later call cost 0.1 ms. Its testing review measured
two defects, neither on 0.16.0 nor on 1.0.0:

- after a file is added, `p.getSourceFiles()` lists the old files while a rule's
  `node.getProject().getSourceFiles()` over the same project lists the new one: the rule's link reads
  the project when it judges, the kept list does not;
- after a file is deleted, reading it from a later call's list throws `NativeHostError` (the engine
  can no longer send its view), where 1.0.0 no longer listed it.

A project's list holds the files its imports pull in, so the engine cannot list it without parsing
it. **To decide:** keep the list with a fingerprint of what it was read from (the tsconfigs, the
folders the include walk visited, each listed file's size and time), which the engine checks on each
call at the cost of a stat per file; on a change the project is listed again, as on 1.0.0, so a rule and
its caller agree and a deleted file drops out. Or keep the engine's read of a project a caller lists
(finding 6026 chose not to, for memory).

## Verification

- [ ] Red first, on a count: a second `getSourceFiles()` of an unchanged project makes no read of it.
- [ ] A rule and its caller list the same files after a file is added; a deleted file is not listed.
- [ ] The time per call measured before and after.

Deferred: none
