# Bug 0720: a link's kept project read is handed to every later rule unchecked

## Status

- **State:** Draft — measured 2026-12-14 on 1.0.1's engine (8aac9a81), while fixing
  [bug 0716](./fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md). An engine fix was built and measured (2026-12-14, below), and stopped at a design
  question on the host: back for a decision.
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

Two more per-handle reads are of the same class (the enforcement review of
[bug 0716](./fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md)): a preset's discovery read a link keeps (`Link::discovered`, filled by
`presets::expand_loading`), so which rules a preset builds can stay on an old read; and
eess-crossvalidate's per-handle projects (`native/crates/eess-crossvalidate-native/src/ts.rs`, kept
by `eess-seam`'s `crossvalidate.rs`). `Link::unused` is keyed as `Link::projects` and goes with it.
On the link-kept branch of `Link::listed` the answer's `reads` is the registry's count beside the
link's unchecked paths, so a host reading `reads` as "kept, not read again" is misled exactly here.

eess-ts 0.16.0 kept its ts-morph project until `resetProjectCache()` too, but its rule and its caller
read that one project; here the selection is the link's read and the list the registry's.

## Fix

**Built, not merged** (commit e23c2e2a on the local branch `wip/0720-kept-reads`, 2026-12-14). Every
read a handle keeps across requests (the link's projects and their unused exports, a preset's
discovery, a check run's projects, eess-crossvalidate's) kept the fingerprint of its read
(`loading::Holding`) and was handed to a later request only while it held, checked once a request.
What it showed:

- **It works in the engine.** On one handle, after each of the record's three changes, the second
  rule's selection, its list and the caller's list were a fresh process's; a preset's discovery, a
  check run and a crossvalidate binding on a reused handle each followed the disk; each check,
  sabotaged by hand, went red. A reused handle's later rule paid about 1.7 ms for the check on this
  repository's `packages/ts` (rule 2: 1.5 to 2.2 ms on 1.0.1 and on [bug 0716](./fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md)'s fix, 3.2 to 3.3 ms;
  machine under load); [bug 0703](./fixed/0703-eess-ts-sends-a-nodes-whole-file-with-every-call-about-it.md)'s `getElementName` and [bug 0705](./fixed/0705-a-projects-getsourcefiles-reads-the-project-again-on-every-call.md)'s kept list were as before.
- **The host keeps views across reads** (the design question). A handle's views (`Views`,
  `packages/ts/src/native-view.ts`) are kept for the handle's life, each replaced only when the engine
  sends that file again; `getSourceFiles()` in a rule asks only for the views it holds none of. Once
  the engine judged a later rule on a new read, the host refused the project's files ("a file of the
  project changed since the engine read it", set for good the first time a file came with another
  text). Taking that refusal away, as the build did, let one rule read two versions of the project:
  its element's new text and another file's old text through `getProject()` (the enforcement review,
  `rev-enf/rule-texts2.mjs`): a silent mix where there had been a loud refusal. So the build was set
  aside. The same holding outside a rule is [bug 0722](./0722-getsourcefiles-hands-out-a-files-old-view-after-it-changed.md), on 1.0.1 already.

**To decide.** How a host view is tied to the read it came from: the engine names the read in each
answer (a read number) and the host drops, or refuses, a view of another read; or the engine names
the paths whose held version is not the current read's; or the refusal stays, scoped to the rule in
which a file was re-sent. The engine half above stands as it was built once that is decided. The registry's own checks (`shared_read`,
`listed`, `held_read`) re-stat every path at each call, several in one rule; the architect review of
[bug 0716](./fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md) asks that they take this build's once-a-request cadence too.

**Seen while building it.** On a project read within two seconds of a change the engine reads it
more than once in one request where more than one part asks the registry, and while the disk is still
changing those reads can differ; and eess-seam's tests failed once in seven runs on that build, on a
test the kept output did not name.

## Verification

- [ ] Red first, through `@nielspeter/eess-ts`: after a file is deleted, the next rule over the project
      selects what a fresh process selects.
- [ ] A preset's discovery and crossvalidate's projects judged the same way, or recorded apart.
- [ ] `npm run validate` green.

Deferred: none
