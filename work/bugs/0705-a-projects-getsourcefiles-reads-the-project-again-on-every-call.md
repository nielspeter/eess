# Bug 0705: a project's getSourceFiles() reads the project again on every call

## Status

- **State:** Draft — reproduced 2026-12-14 on `perf/per-call-resend`.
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

Keep the list, not the read: a project's paths once listed answer the next call, the read still
dropped. Which project is the same project, and whether the list is read once (0.16.0) or follows the
disk (1.0.0), is the fix's to settle against stock and record; the memory of the read stays as finding
6026 left it.

## Verification

- [ ] Red first, on a count: a second `getSourceFiles()` on one project makes no read of it.
- [ ] The listing as decided for a file added after `project()`, with its record.
- [ ] The time per call measured before and after.

Deferred: none
