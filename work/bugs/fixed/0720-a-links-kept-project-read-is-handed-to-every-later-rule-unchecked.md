# Bug 0720: a link's kept project read is handed to every later rule unchecked

## Status

- **State:** Fixed — 2026-12-14, on `fix/0716-0705-project-fingerprint`, by the design
  [spike 0726](../../spikes/0726-how-a-host-view-is-tied-to-the-read-it-came-from.md) decided: every
  read a handle keeps is handed out only while it holds, the engine names each answer's read by its
  content, and the host hands out no view of another read.
- **Severity:** High — a rule judges a project as it was before a file was added, deleted or edited,
  where a fresh process judges it as it is: a deleted file is still selected, an added one is not.
- **Origin:** self-found · building [bug 0716](./0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md)'s fix.
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

## Symptom

One process, one handle: a rule `modules(p).should().satisfy(c)` runs, a file of the project changes,
the same rule runs again. Its selection is the first run's in each change measured; in these three,
its condition's `getProject().getSourceFiles()` and the caller's `p.getSourceFiles()` list the changed
project, as a fresh process does (in a fourth, `lib/e.ts` created beside the `lib/e/index.ts` an
import found, the lists were stale too on 1.0.1: that half was [bug 0716](./0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md)).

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
[bug 0716](./0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md)): a preset's discovery read a link keeps (`Link::discovered`, filled by
`presets::expand_loading`), so which rules a preset builds can stay on an old read; and
eess-crossvalidate's per-handle projects (`native/crates/eess-crossvalidate-native/src/ts.rs`, kept
by `eess-seam`'s `crossvalidate.rs`). `Link::unused` is keyed as `Link::projects` and goes with it.
On the link-kept branch of `Link::listed` the answer's `reads` is the registry's count beside the
link's unchecked paths, so a host reading `reads` as "kept, not read again" is misled exactly here.

eess-ts 0.16.0 kept its ts-morph project until `resetProjectCache()` too, but its rule and its caller
read that one project; here the selection is the link's read and the list the registry's.

## Fix

The engine half was built first and set aside (e23c2e2a on `wip/0720-kept-reads`): taking the host's
refusal away let one rule read two versions of the project. [Spike 0726](../../spikes/0726-how-a-host-view-is-tied-to-the-read-it-came-from.md)
measured where the host keeps views and decided option (a): the engine names each answer's read by its
content, the host hands out no view of another read, and a change during a rule is refused by name.

- **Every read a handle keeps is handed out only while it holds** (the set-aside engine half, taken
  whole): a link's projects and their unused exports, a preset's discovery, a check run's projects
  and eess-crossvalidate's projects each keep the fingerprint of their read (`loading::Holding`),
  checked once a request, and are read again once it no longer holds.
- **A read is named by its content** (`Project::content`, `project::name_by_content`): its files'
  paths in order, each file's text and each tsconfig's compiler options, hashed once per read. Two
  reads of the same texts have one content, so within two seconds of a change, where the engine reads
  the project again on every request, the host fetches nothing again (a read number made it fetch
  every view on every call, [spike 0726](../../spikes/0726-how-a-host-view-is-tied-to-the-read-it-came-from.md) finding 5). Every answer about a project's files names it: a
  call back and a selection (`content`), `projectFiles`, `exportedDeclarations` and `fileViews`.
- **A view of a file the read holds is the read's.** `fileViews` names the call's project, and the
  engine serves a file its read holds from that read, any other from the disk as before.
- **The host forgets its views when the engine says.** Where the project a rule is judged on holds
  another text of a file the engine sent the host, the engine forgets what it sent (`Sent::meet`) and
  the first call or answer that hands the host views says `"forget": true`, once; the host then drops
  every view and checker (`Views.forget`) and is sent again what it is handed. A view the engine sent
  is then always of a text the read holds; a view the host asked for carries the content it came from
  and is asked for again under another (`Views.fetchPaths`).
- **A change during a rule is refused by name.** Inside a call back, an answer about the call's
  project of another content refuses the view: "the project changed while the rule ran". The 1.0.1
  refusal ("a file of the project changed since the engine read it") is gone: it covered only a
  re-sent element and left a change to any other file silent ([spike 0726](../../spikes/0726-how-a-host-view-is-tied-to-the-read-it-came-from.md) finding 1).
  The refusal names its remedy: "the project changed while the rule ran: run the rule again".
- **A project's checker is of the read it was built under** ([spike 0726](../../spikes/0726-how-a-host-view-is-tied-to-the-read-it-came-from.md) finding 9): another
  content of the project drops that project's checker (`Views.content`, per project, so a handle that
  judges two projects in turn keeps each one's), and the next reads the disk again. Without it, a
  type read from a file the engine never sent (an import of the element's file) stayed the old
  program's beside the new read's texts (the enforcement review).
- **An element held across a change is refused by name.** Its `getProject()` and
  `getExportedDeclarations()` refuse once the handle no longer holds its view, forgotten or sent again
  with another text (`Views.stillHolds`): "… ask for the rule's elements again", inside a call back too. Without it, a later rule on the
  handle moved the read an element from `subjects()` was answered under, and it was handed the new
  read's files beside its own old text (the enforcement review).

What it costs (`packages/ts/src` copied, 133 files, `getSourceFiles()` and every file's text, three
runs each, load 4 to 6): a held call 0.6 to 1.3 ms, as before; the first call after a change 94 to 98
ms, with the new text (before: 21 to 23 ms, the old text); within two seconds of a change, a held call
20 ms, as before (no view fetched again), and the first one 154 to 161 ms (each batch of views reads
the unsettled project again); the cold call 289 to 296 ms against 260 to 276 (the first view asked
after a list that kept no read reads the project again). A reused handle's later rule on `packages/ts`
(775 files) 3.2 to 4.3 ms against 1.6 to 2.8 (the fingerprint check). [Bug 0703](./0703-eess-ts-sends-a-nodes-whole-file-with-every-call-about-it.md)'s `getElementName` (21 to 23 and 28 to 30 µs) and
[bug 0705](./0705-a-projects-getsourcefiles-reads-the-project-again-on-every-call.md)'s kept list (1.7 to 2.4 ms, first call 151 to 154 ms) are as before.

**Left, recorded here** (the reviews' residuals). A program a checker builds from the disk can still
differ from the read within two seconds of a change ([spike 0726](../../spikes/0726-how-a-host-view-is-tied-to-the-read-it-came-from.md) finding 9), as on 1.0.1.

- **Held by construction only, no test drives them:**
  - The once-only `forget` in a call asked again for views (`{"wants"}`): `forgetting`, the first
    round only.
  - A lost `forget`, where the host call fails after `take_forget`, is not set again. Only a failure
    inside eess can lose it.
- **`Sent::meet` passes a project with no content** (one built by hand, whose texts the host owns)
  without comparing: a door that judged a disk project with no content would skip it silently.
- **With an engine before this one** (which names no content), the host's same-read checks are off,
  as on 1.0.1 but without 1.0.1's refusal.
- **The `elements` operation** judges an element given to `condition.evaluate()` on the views' read,
  checked once a rule, whatever read the element came from (as before).
- **Checked by review only, no sabotage row** (each guards a race between two requests, or a door no
  test reaches alone):
  - `fetchAll`'s check of the read its views came from;
  - the `fileViews` call site that names the project (`a_files_view_is_the_reads_not_the_disks` calls
    `view_in` directly);
  - `forget` dropping the checkers;
  - the link dropping a stale read's unused exports.
- **Each request inside a call back checks its link's kept read again,** and so does each batch of
  views outside a rule.
- **The files the engine sends no view of** are not tied to a read: [bug 0729](../0729-a-file-the-engine-sends-no-view-of-is-handed-from-before-it-changed.md).
- **The eess-seam run that failed once in seven** while the first build was measured: four green runs
  since were no evidence (they happen 54% of the time at that rate; the no-hacks audit). Its likely
  cause: `a_handle_keeps_sixteen_projects_judged_round_and_round` asserts the process-wide registry's
  read numbers of 16 projects, and a test beside it in the seam's one test program lists
  `PROJECTS_AT_MOST + 4` projects, so run in parallel it can evict them (the registry keeps 32 lists).
  The test now runs alone in its process, `native/crates/eess-seam/tests/registry_reads.rs`, as
  `parse_count.rs` does; a listing error stops it rather than reading as read number 0 (2026-12-15).

## Verification

- [x] Red first, through `@nielspeter/eess-ts`, on 1.0.1's engine and on this branch's engine before
      the fix: `packages/ts/tests/native-project-read-holds.test.ts` (the three one-handle cases,
      each the next rule's selection, its list and the caller's against a fresh process; a preset's
      discovery) and `packages/ts/tests/native-view-follows-the-read.test.ts` (the spike's rows in a
      rule; a change during a rule refused by name; within two seconds of a change, no view fetched
      again; a file two projects share). eess-crossvalidate:
      `packages/crossvalidate/tests/ts-project-follows-the-disk.test.ts`; a check run:
      `native/crates/eess-seam/tests/seam/two_handles.rs`
      `a_check_on_a_reused_handle_reads_a_changed_project_again`. The crossvalidate case was red on
      both engines (`expected [] to deeply equal [ StringMatching{…} ]`); the check run's red is the
      sabotage row that removes its check, which restores the code before the fix, not a run on the
      old engine.
- [x] Added after the testing and enforcement reviews, each red with its guard removed: a type read
      from a file only the program read, after it changed; an element from `subjects()` held across
      a change and a later rule, refused, then asked for again and agreeing.
- [x] A preset's discovery and crossvalidate's projects judged the same way (above).
- [x] Each guard broken by hand and seen red: the link's, a preset's, a check run's and
      crossvalidate's checks; the content made a read number; `Sent::meet` made a no-op; the host's
      forget, its same-read check at `getSourceFiles()`, its fetch of a view of another read, the
      checker kept across reads, the held element's check; the view served from the disk
      (`a_files_view_is_the_reads_not_the_disks`).
- [x] `npm run validate`'s parts as recorded in the build report; recorded cases unchanged.

Deferred: none
