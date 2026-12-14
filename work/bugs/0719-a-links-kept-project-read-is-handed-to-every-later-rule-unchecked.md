# Bug 0719: a link's kept project read is handed to every later rule unchecked

## Status

- **State:** Draft — measured 2026-12-14 on 1.0.1's engine (8aac9a81), while fixing
  [bug 0716](./fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md).
- **Severity:** High — a rule judges a project as it was before a file was added, deleted or edited,
  where a fresh process judges it as it is: a deleted file is still selected, an added one is not.
- **Origin:** self-found · building [bug 0716](./fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md)'s fix.
- **Reported:** 2026-12-14

## Symptom

One process, one handle: a rule `modules(p).should().satisfy(c)` runs, a file of the project changes,
the same rule runs again. Its selection is the first run's in each change measured; in these three,
its condition's `getProject().getSourceFiles()` and the caller's `p.getSourceFiles()` list the changed
project, as a fresh process does (in a fourth, `lib/e.ts` created beside the `lib/e/index.ts` an
import found, the lists were stale too on 1.0.1: that half was [bug 0716](./fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md)).

| change                                       | the second rule's selection        | its list, the caller's, a fresh process's   |
| -------------------------------------------- | ---------------------------------- | ------------------------------------------- |
| `src/c.ts` added under `include`             | `src/a.ts lib/b.ts lib/e/index.ts` | `src/a.ts src/c.ts lib/b.ts lib/e/index.ts` |
| `lib/b.ts` deleted                           | `src/a.ts lib/b.ts lib/e/index.ts` | `src/a.ts lib/e/index.ts`                   |
| `src/a.ts` edited to import a new `lib/d.ts` | `src/a.ts lib/b.ts lib/e/index.ts` | `src/a.ts lib/b.ts lib/d.ts`                |

So one rule judges one project and lists another.

## Root cause

A link keeps each project a rule read (`Link::keep`, `native/crates/eess-ts-native/src/serve.rs`), up to
32 a handle (`PROJECTS_AT_MOST`, trimmed between requests), and hands the kept read to every later
request that names the same project, with no check of the disk. `Link::listed` answers
`getSourceFiles()` from that read too, where the link keeps it under the call's key (after an
`exportedDeclarations` call of the same project). `resetProjectCache()` has no native counterpart
(`NO_STATE_HERE`, `native/crates/eess-ts-native/tests/function_cases.rs`), so nothing lets it go.

eess-ts 0.16.0 kept its ts-morph project until `resetProjectCache()` too, but its rule and its caller
read that one project; here the selection is the link's read and the list the registry's.

## Fix

To decide. [Bug 0716](./fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md)'s fingerprint (`crate::disk::Fingerprint`) can judge the link's kept read as it
judges the registry's, once for each rule begun, as the views' kept reads are checked
([finding 5646's cadence](../../native/crates/eess-ts-native/src/elements_only.rs)); or the link
keeps no read across requests and takes the registry's each time. Either must keep one rule on one
read.

## Verification

- [ ] Red first, through `@nielspeter/eess-ts`: after a file is deleted, the next rule over the project
      selects what a fresh process selects.
- [ ] `npm run validate` green.

Deferred: none
