# Bug 0705: a project's getSourceFiles() reads the project again on every call

## Status

- **State:** Fixed — 2026-12-14, on `fix/0716-0705-project-fingerprint`: the engine keeps a project's
  list beside its shared read, and answers a later call from it while the read's fingerprint holds.
- **Severity:** Medium — each call cost as much as reading the project: 134 to 180 ms for this
  repository's `packages/ts` where eess-ts 0.16.0 took 0.4 to 5.5 ms; a caller that asks per test or
  per rule paid it each time.
- **Origin:** self-found · [spike 0702](../../spikes/0702-what-a-function-called-outside-a-rule-costs.md), cause 3.
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

## Symptom

`project('packages/ts/tsconfig.json').getSourceFiles()`, four calls on one project (770 files): 178.3,
177.0, 174.5 and 171.4 ms on 1.0.1; 1.3, 0.7, 0.5 and 0.4 ms on 0.16.0. A CPU profile puts all of it
in the engine (`judgedOn`, 699 of 740 ms).

It also lists differently: a file added to the project's folder after `project()` is listed by the
next call on 1.0.1, and not on 0.16.0, whose project was read once.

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
(`packages/ts/src/native-collect.ts`). For a project the link does not keep, the engine read it, listed
its files and dropped the read (`Link::listed`, `native/crates/eess-ts-native/src/serve.rs`), on
purpose: a rule file that asks only for its files should not hold the whole read to the end of its run
(finding 6026). Nothing kept the list itself, so the next call read the project again.

## Fix

**Tried and withdrawn (2026-12-14).** Keeping the list in the record the host keeps per project
(`OutsideViews`), until `resetProjectCache()`, made a later call cost 0.1 ms. Its testing review measured
two defects, neither on 0.16.0 nor on 1.0.0: after a file was added, `p.getSourceFiles()` listed the old
files while a rule's `node.getProject().getSourceFiles()` over the same project listed the new one; after
a file was deleted, reading it from a later call's list threw `NativeHostError`.

**Built** ([spike 0714](../../spikes/0714-what-a-projects-file-list-depends-on-and-what-checking-it-costs.md)'s decision). The engine's registry keeps each project's list beside the shared read,
with the fingerprint of the read it came from ([bug 0716](./0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md): every path the read touched, with its stamp or its
absence), and answers a later `projectFiles` from it while that fingerprint holds
(`loading::listed`, `native/crates/eess-ts-native/src/loading.rs`). On any change the project is read
again, through the shared read, which the same fingerprint judges: a rule's list and its caller's are
judged by one test, so they agree by construction, and a deleted file drops out. The engine still
drops the read itself (finding 6026); a kept list holds the paths and the fingerprint, about 0.51 MB
for `packages/ts`. The registry keeps the lists of the last 32 projects listed (`LISTS_AT_MOST`, as many
as a handle keeps projects), the one asked for longest ago let go first.

The answer carries `read`, the number of the engine's read the list came from (named in
`native/conformance/eess-plan-1.schema.json`): every read of the registry's takes the next number of
one process-wide counter, never reset (`loading::read_through`), so two answers of one number come
from one read: what the test below tells a kept list from a read again by. (A first build counted
reads per project in a map cleared at 4,096 projects, which could report "no read" after one; the
architect review.)

**Measured** on this repository's `packages/ts` (774 files), Linux x64, Node 24, four calls of one
`project()` a run, three runs each:

| build    | call 1        | calls 2 to 4   | RSS after the four calls |
| -------- | ------------- | -------------- | ------------------------ |
| 0.16.0   | 1.0 to 4.8 ms | 0.36 to 5.5 ms | +0 to +19 MB             |
| 1.0.1    | 136 to 163 ms | 134 to 180 ms  | +13 to +14 MB            |
| this fix | 162 to 227 ms | 1.9 to 2.6 ms  | +13 MB                   |

(0.16.0 reads the project in `project()`, before the first call is timed.) The kept list and its
fingerprint, counted in the engine: 0.51 MB, three runs alike; a later call measured there, 1.2 to 1.7 ms.

**The bound** (the architect review). The kept lists are a bound of their own beside the kernel's
(`bounded::Arrivals`, weighted, first in first out): process-wide, shared by threads and with no
request to attach a "never trim what the last brought" to, they are let go by least recent ask, 32 of
them. A list's fingerprint grows with every path its read touched (0.51 MB for 774 files), so 32 lists
of a large workspace can hold hundreds of MB, which `loading::held_bytes` does not report to the host;
a weighted bound through the kernel's map, once it has one, would bound the memory. `LISTS_AT_MOST`
matches the seam's `PROJECTS_AT_MOST` in prose only, and per process where that is per handle. The
slots and the lists are two maps on one key with two rules; one record per project would leave one.

**Paths, not texts.** The kept list follows the disk by its paths; the host hands out a held file's
old view inside it ([bug 0722](../0722-getsourcefiles-hands-out-a-files-old-view-after-it-changed.md), on 1.0.1 already).

**Residual.** A project whose read touched a path changed less than two seconds before is read again at
each call until two seconds have passed (the racy rule, [bug 0716](./0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md)).

## Verification

- [x] Red first, through the answer's read number: `packages/ts/tests/native-project-read-holds.test.ts`
      `it('a second getSourceFiles() of an unchanged project makes no read of it')`, the engine's answers
      read by `answeredDuring` (`packages/ts/tests/support/sent-to-engine.ts`): red on 1.0.1's engine
      (no number) and on the first commit's (then a count: `expected 2 to be 1`, the second call read
      the project), green on the fix. In the engine: `loading.rs` `a_projects_list_is_kept_while_its_read_holds`.
- [x] A rule and its caller list the same files after a file is added, after a listed file is deleted,
      and after a file is edited to import a new one, as a fresh process lists them: the three
      `it('after a file added under the include, …')`, `it('after a listed file deleted, …')` and
      `it('after a file edited to import a new one, …')` cases of that file (each also green on 1.0.1;
      they are the cases the withdrawn fix broke). Sabotaged by hand: the kept list answered without
      its fingerprint, and six of the file's seven cases went red.
- [x] The bound and its order: `loading.rs` `the_kept_lists_are_bounded` (35 projects listed: never more
      than 32 kept; the last listed answered with no read, the first read again), red with the eviction
      left out.
- [x] The time per call measured before and after, above.
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.

Deferred: none
