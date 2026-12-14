# [Spike 0726](./0726-how-a-host-view-is-tied-to-the-read-it-came-from.md): how a host view is tied to the read it came from

Run 2026-12-14, time-boxed to an hour (it used about 15 minutes of wall clock), on
`fix/0716-0705-project-fingerprint` at a9392960. It decides the host half that stopped
[bug 0720](../bugs/fixed/0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md)'s engine
fix (set aside at e23c2e2a on `wip/0720-kept-reads`), and with it
[bug 0722](../bugs/fixed/0722-getsourcefiles-hands-out-a-files-old-view-after-it-changed.md). The engine
can now tell whether a kept read still holds
([bug 0716](../bugs/fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md));
eess-ts keeps each file's view for a handle's whole life and asks only for views it does not hold. The
question: how a view is tied to the read it came from, so that no rule and no caller reads two
versions of a project. The options on record were (a) a read number in each answer, (b) the engine
naming the paths whose held view is stale, (c) the refusal scoped to the current rule. No source
changed: the prototype lived in this spike's own worktree and is not committed.

## Method

- **Paths.** `packages/ts/src/native-view.ts` (`Views`), `packages/ts/src/native-collect.ts` (the
  handle's views, the views outside a rule) and the engine's answers they read
  (`native/crates/eess-ts-native/src/serve.rs`, `host_view.rs`, `exported.rs`), read for every place a
  view is kept, fetched or handed out. Line numbers are at a9392960.
- **Libraries.** Three engines, each with this branch's host: 1.0.1's (`baseline`), the
  [bug 0716](../bugs/fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md)
  fix at 8bc513cf (`0716`, before
  [bug 0721](../bugs/fixed/0721-eess-tss-judgement-time-resolution-keeps-disk-caches-for-the-process.md)),
  and the set-aside engine at e23c2e2a (`0720`, kept reads checked; the host it was built with
  removed the refusal, the host here keeps it).
- **Cases.** One process, one handle, a fixture `src/a.ts`, `src/b.ts` (`include: ["src"]`), settled,
  a change, 2.2 s, then the same again. A rule `modules(p).that().resideInFile('**/a.ts')` whose
  condition reads its element's text, and `b.ts` through `getProject().getSourceFiles()`: its text and
  its `getExportedDeclarations()`. Outside a rule: `p.getSourceFiles()` and each file's text and
  statements (the reproduction of
  [bug 0722](../bugs/fixed/0722-getsourcefiles-hands-out-a-files-old-view-after-it-changed.md)).
- **Prototype.** Option (a) on the host alone, outside a rule: the views a project's
  `getSourceFiles()` hands out were tagged with the `reads` the engine already answers with its list,
  and dropped when it differed. In-rule, (a) needs the engine to name its read in a rule's answer,
  which no library here does; that half was not built.
- **Costs.** `packages/ts/src` copied (133 files, 1.1 MB, `include: ["src"]`): `getSourceFiles()` and
  every file's `getFullText()`, cold, held three times, after one file's edit, and held again; three
  runs each, prototype on and off. A content id of one read (each file's text hashed as
  `host_view::text_key` does, then the paths and hashes) timed in a release build, five runs.

Linux x64, Node 24; load average 2 to 3 for the costs, 3 to 21 for the cases.

## Measured

### Where the host keeps views, and how a stale one reaches a caller

| #   | holder                                                                                                                        | path to the caller                                                                                                                          | today                                                                                        |
| --- | ----------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| 1   | a handle's `Views` (`viewsByHandle`, `native-collect.ts:2116`), for the handle's life                                         | `getProject().getSourceFiles()` in a rule: `nativeProjectFiles` fetches only the paths it holds none of (`native-view.ts:2479`, `:2711`)    | a held view whatever the engine read since                                                   |
| 2   | the same                                                                                                                      | `getExportedDeclarations()`: the engine's spans, from the disk now (`exported.rs:621`), mapped onto the held view (`native-view.ts:2681`)   | a declaration named by the new text, its node from the old                                   |
| 3   | the same                                                                                                                      | a rule's elements: the engine re-sends a file only when its text's hash differs from what it sent this handle (`Sent`, `host_view.rs:1604`) | current, by the hash                                                                         |
| 4   | the views outside a rule (`outsideViews`, `native-collect.ts:2134`), per project, until `resetProjectCache()`, across handles | `p.getSourceFiles()`: held paths handed again (`:2189`), and a handle's views copied in (`takeFrom`, `:2168`)                               | [bug 0722](../bugs/fixed/0722-getsourcefiles-hands-out-a-files-old-view-after-it-changed.md) |
| 5   | views fetched by path (`fileViews`)                                                                                           | read from the disk now (`serve.rs:510`), not from the read the list and the rule came from                                                  | agree only while the disk does                                                               |
| 6   | the handle's checkers, by tsconfig                                                                                            | a type read: dropped only when a file is re-sent with another text (`native-view.ts:2507`)                                                  | a program older than the read, unless a view was re-sent                                     |

The 1.0.1 refusal ("a file of the project changed since the engine read it", `native-view.ts:2475`)
fires only on path 3's re-send. Nothing ties paths 1, 2, 4, 5 or 6 to a read.

### The cases (the rule's second run, or the caller's second list)

| case                                                                              | baseline                                | 0716                         | 0720 engine, refusal kept                                   |
| --------------------------------------------------------------------------------- | --------------------------------------- | ---------------------------- | ----------------------------------------------------------- |
| `a.ts` and `b.ts` edited; the rule reads `b.ts`'s text                            | stale, whole                            | stale, whole                 | **refused** (the 1.0.1 refusal)                             |
| only `b.ts` edited; the rule reads `b.ts`'s text                                  | stale, whole                            | stale, whole                 | **old `b.ts`, silent**: the rule was judged on the new read |
| only `b.ts` edited, `b` renamed `q` (same spans); the rule reads `b.ts`'s exports | **`q` → node `b = 2`, silent**          | **same**                     | **same**                                                    |
| only `b.ts` edited, `b2` added; its exports                                       | refused (no node at 32-38)              | refused                      | refused                                                     |
| outside a rule: `a.ts` edited, `c.ts` added                                       | `c.ts` listed, `a.ts` old (1 statement) | same                         | same                                                        |
| the same, prototype (a) on                                                        | (no `reads`)                            | **`a.ts` new, 2 statements** | **`a.ts` new, 2 statements**                                |

### What it costs (`packages/ts/src`, 133 files, three runs)

| `getSourceFiles()` and every file's text | today                         | prototype (a), a read count |
| ---------------------------------------- | ----------------------------- | --------------------------- |
| cold (the first call)                    | 396 to 485 ms                 | 381 to 441 ms               |
| held, settled                            | 0.6 to 2.0 ms                 | 0.6 to 2.0 ms               |
| after one file's edit (2.2 s later)      | 26.2 to 27.2 ms, **old text** | 93.9 to 112.8 ms, new text  |
| held again                               | 0.5 to 0.8 ms                 | 0.6 ms                      |
| held, within 2 s of a change (unsettled) | 21.8 to 26.1 ms               | 92.9 to 124.0 ms            |

A content id of one read of the same 133 files: 0.75 to 0.78 ms (five runs), paid only when the engine
reads the project, which costs 22 to 27 ms here (the "after an edit" row of today's column).

## Findings

1. **Keeping the 1.0.1 refusal is not correct, and neither is (c).** The refusal fires when a rule's
   own element is re-sent. A change to any other file leaves no re-send, so on the 0720 engine the
   rule is judged on the new read and hands `b.ts`'s old text with no refusal (row 2). A refusal scoped
   to the rule that re-sends a file fails the same way, and in every later rule, which re-sends
   nothing. The refusal's own case (row 1) is the only one it covers.
2. **A silent mixed answer already exists on 1.0.1 and on the 0716 fix**, apart from the kept read.
   `getExportedDeclarations()` is computed from the disk now (`exported.rs:621`) and mapped onto a held
   view: renamed in place, `b.ts` answers an export `q` whose declaration reads `b = 2` (row 3). The
   refusal in row 4 is luck of spans. This is in scope: it is path 2 of the same holding, and the
   same design closes it.
3. **There are three sources of a file's text, not two.** The kept read (the list, the rule), the disk
   at the moment of a request (`fileViews`, exports) and the host's held views. "One rule is judged
   on one read" needs all three to be one: the engine must answer a view and an export of a file its
   read holds from that read, not from the disk.
4. **A read number closes [bug 0722](../bugs/fixed/0722-getsourcefiles-hands-out-a-files-old-view-after-it-changed.md).**
   The prototype, on the host alone with the `reads` the list already carries, turned row 5 into a
   fresh process's answer on both the 0716 and the 0720 engine, at no cost to a held call.
5. **A read number must name content, not a read.** Within two seconds of a change the engine reads
   the project again on every request (an unsettled read never holds). A count of reads then changes
   on every call, and the host fetched every view again each time: 93 to 124 ms a call against 22 to
   26 ms. A content id (the read's paths and each file's text hash) is the same for two reads of the
   same texts, costs 0.77 ms per read, and nothing on a read that holds.
6. **Dropping every view on a change is affordable here.** After an edit, the next full listing with
   texts cost 94 to 113 ms instead of 26 to 27 ms (a stale answer): about 70 to 85 ms once per change,
   against 380 to 490 ms for the first call. Naming only the changed paths would save most of that, at
   the price of the engine knowing what each host store holds (finding 7).
7. **(b) alone is not correct by construction.** The engine knows what it sent a handle (`Sent`), not
   what the views outside a rule hold: they outlive the handle. Inside a rule, a held view whose text
   differs from what the engine names now is either an older rule's (replace it) or a change during
   this rule (refuse); only the read the rule was judged on tells which. (b) needs (a) for that, and
   is then an optimisation of finding 6's refetch.
8. **(a) is [bug 0703](../bugs/fixed/0703-eess-ts-sends-a-nodes-whole-file-with-every-call-about-it.md)'s
   pattern, mirrored.** There the host owns the text, numbers its versions (realm, id, version) and
   the engine answers `heldMissing` for a version it no longer keeps. Here the engine owns the read:
   it names the version, the host keeps views under it, and a view of another version is not handed
   out.
9. **The checkers ride on the same id.** A checker built under one read is dropped when the id
   changes, and the next is built over a program of its own, as the `changed` flag does today on a
   re-send. A program read from the disk after the engine's read can still differ from it within the
   two-second window; that is 1.0.1's behaviour on its re-send path and is not made worse.

## Recommended

Option (a), with the read named by its content, built with
[bug 0720](../bugs/fixed/0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md)'s engine
half and closing [bug 0722](../bugs/fixed/0722-getsourcefiles-hands-out-a-files-old-view-after-it-changed.md)
(one cause: a view not tied to a read).

- **The engine.** Each project read carries a content id (its paths, each file's text hash and its
  options). Every answer that names a project's files carries the id it used: a rule's answer and a
  callback's call, `projectFiles`, `exportedDeclarations`, `fileViews`. A view and an export of a file
  the read holds come from the read, not the disk (finding 3); other files (a library's declarations)
  from the disk, as now. When a link's kept read is replaced by one with another id, the link forgets
  what it sent the handle (`Sent`), so the next rule re-sends its elements.
- **The host.** A handle's views carry the id they are of; an answer with another id drops them and
  the checkers, and its own files are held under the new id. The views outside a rule carry the id per
  project and are dropped the same way; `takeFrom` copies only views of the same id. Inside a callback,
  an answer whose id differs from the one the rule was judged on is refused by name ("the project
  changed while the rule ran"): a loud refusal only where the disk changed during the rule. The 1.0.1
  refusal goes; it is subsumed.
- **What it costs.** A held call: nothing measurable (0.6 to 2.0 ms either way). After a change: the
  views a caller reads again, about 70 to 85 ms for all of `packages/ts/src`, once per change. Per
  read: 0.77 ms for the id. Per rule on a settled project: the fingerprint check the engine half
  already pays (about 1.7 ms, [bug 0720](../bugs/fixed/0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md)'s measurement), and one id compared.
- **The tests.** Red first through `@nielspeter/eess-ts`, each against a fresh process's answer: the
  table's rows 1, 2 (only `b.ts` edited), 3 (renamed in place, the exports) and 5
  ([bug 0722](../bugs/fixed/0722-getsourcefiles-hands-out-a-files-old-view-after-it-changed.md)), and a
  held call within the unsettled window that fetches no view again (finding 5's sabotage: an id by read
  count goes red on a fetch counter).

Built as two pieces: (1) the engine's id and the read-served views and exports, behaviour unchanged
for a host that ignores the id; (2) the host's tagging, the dropped refusal, and the tests.

**Decision** (2026-12-14): option (a), the engine naming each answer's read by its content, the host
handing out no view of another read, and refusing only a change during a rule. It is the one option
correct by construction on every path measured: keeping the refusal, and (c), leave `b.ts`'s old text
silent on the 0720 engine; (b) cannot tell an older rule's view from a change during this rule. It
costs nothing on a held call, about 70 to 85 ms once per change on `packages/ts/src`, and 0.77 ms per
read. It closes [bug 0722](../bugs/fixed/0722-getsourcefiles-hands-out-a-files-old-view-after-it-changed.md)
and the silent export mix of finding 2. A read count in place of a content id was measured to fetch
every view on every call within two seconds of a change, and is not the design.

**Built** (2026-12-14) in [bug 0720](../bugs/fixed/0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md),
[bug 0722](../bugs/fixed/0722-getsourcefiles-hands-out-a-files-old-view-after-it-changed.md) and
[bug 0727](../bugs/fixed/0727-getexporteddeclarations-maps-the-disks-exports-onto-an-old-view.md), as
decided; the in-rule half measured there.

## Not measured

- The in-rule half. No engine here names its read in a rule's answer, so the rule rows were measured
  as defects, not as fixed; the prototype covered the views outside a rule only.
- The refused-during-a-rule case: how often a callback meets another read on a real build that writes
  inside the window ([bug 0720](../bugs/fixed/0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md)'s
  "seen while building it").
- The cost on the full `packages/ts` project (773 files with its tests,
  [spike 0714](./0714-what-a-projects-file-list-depends-on-and-what-checking-it-costs.md)) and on a larger
  adopter project; finding 6's refetch scales with the files a caller reads again.
- Naming only the changed paths, (b) on top of (a). Left until a larger project shows the refetch
  matters.
- The checker's program against the read within the two-second window (finding 9), and a library's
  declarations read from the disk after the read.
- A preset's discovery and eess-crossvalidate's projects: they hand no views to a host.
