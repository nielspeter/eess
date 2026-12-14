# Bug 0705: a project's getSourceFiles() reads the project again on every call

## Status

- **State:** Fixed — 2026-12-14, on `perf/per-call-resend`: a project is listed once, until
  `resetProjectCache()`, as ts-morph read it once.
- **Severity:** Medium — each call costs as much as reading the project: 171 to 178 ms for this
  repository's `packages/ts` where eess-ts 0.16.0 took 0.4 to 1.3 ms; a caller that asks per test or
  per rule pays it each time.
- **Origin:** self-found · [spike 0702](../../spikes/0702-what-a-function-called-outside-a-rule-costs.md), cause 3.
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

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

The host keeps the list in the record it already keeps per project for `getSourceFiles()`
(`OutsideViews.paths`, `packages/ts/src/native-collect.ts`), which `resetProjectCache()` drops: the
engine is asked for a project's files once, and its read of the project is still not kept (finding
6026). One `project()` lists its files once, as ts-morph read a project once on 0.16.0; a file added
afterwards is listed after `resetProjectCache()`, the documented way to make a project read the disk
again (`packages/ts/src/core/project.ts`), as on 0.16.0. On 1.0.0 the next call listed it.

Measured after, same project (771 files): the first call 178.9 ms (the project's read, which 0.16.0
made inside `project()`), then 0.2, 0.1 and 0.1 ms.

A node's `getProject().getSourceFiles()` inside a rule asks the same request, of a project the rule's
link keeps; the engine answers it from that read (`Link::listed`), with no read of its own.

## Verification

- [x] Red first, every request handed the library seen: `packages/ts/tests/native-listed-files.test.ts`
      · `it('a second getSourceFiles() of one project asks the engine for no listing')` (two listings
      before the fix).
- [x] The listing for a file added after `project()`:
      `it('a file added after project() is listed after resetProjectCache(), not before')` in the same
      file (listed before the reset, before the fix).
- [x] The time per call measured before and after (above).

Deferred: none
