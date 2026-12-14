# Bug 0716: eess-ts's shared project read stays stale after a change only resolution sees

## Status

- **State:** Fixed — 2026-12-14, on `fix/0716-0705-project-fingerprint`: every disk read of a project's
  read goes through one recorder, and the shared read and the list kept of it are handed out only while
  the fingerprint the recorder took still holds. On a handle that ran a rule before the change, the
  next rule's own selection is still the old read, the link's: that half of the harm is
  [bug 0720](../0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md)'s, which carries this severity on.
- **Severity:** High — a rule and its caller both judged a project as it was before a file appeared that
  changes how an import resolves, where a fresh process sees the new file: a rule could pass on a
  project it no longer describes.
- **Origin:** self-found · [spike 0714](../../spikes/0714-what-a-projects-file-list-depends-on-and-what-checking-it-costs.md); present in 1.0.1.
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

## Symptom

After a rule has run on a project, creating a file that only module resolution sees (`lib/e.ts` beside a
resolved `lib/e/index.ts`) left both the next rule's `getProject().getSourceFiles()` and the caller's
`getSourceFiles()` on the old read; a fresh process lists `lib/e.ts`. Reproduced through
`@nielspeter/eess-ts` on 1.0.1's engine (8aac9a81).

## Root cause

The shared read (`shared_of`, `native/crates/eess-ts-native/src/loading.rs`) was handed out again while
its tsconfigs read the same and its listed files kept their length and time of modification. Resolution
also read paths that were absent and folders it probed, which nothing recorded, so a file created at
one of them was not seen. About thirty calls reached the disk round any one place ([spike 0714](../../spikes/0714-what-a-projects-file-list-depends-on-and-what-checking-it-costs.md)
finding 2), and two process-wide caches outlived a read (finding 3).

## Fix

[Spike 0714](../../spikes/0714-what-a-projects-file-list-depends-on-and-what-checking-it-costs.md)'s design, built in two commits, then corrected after review.

1. **One recorder, no change in behaviour.** `native/crates/eess-ts-native/src/disk.rs` is the one door
   of a project's read to the disk: the tsconfig read and its include walk, module resolution (the
   resolver's file system, `disk::Disk`), the type directives, the reference directives and the reader
   each ask through a `Door`, which records every path asked. The modules of the read (`tsconfig`,
   `project` and its parts, `loading`) deny `clippy::disallowed_methods` and `disallowed_types` outside
   tests, and `native/clippy.toml` names what they may not call: `std::fs`'s reads and opens, `Path`'s
   disk probes, the kernel stamp's own reads, `FileSystemOs`, `FileSystem::new` and
   `ResolverGeneric::new` (a resolver whose disk is outside the read), `reader::read` and
   `reader::source_text`, and the door outside any read, `disk::plain()`, whose every use there carries
   an `#[expect(…, reason = …)]` saying why it is outside a read (a rule's judgement, a project the host
   holds). The lint is allowed everywhere else (`[workspace.lints.clippy]`), so a test
   (`the_modules_of_a_projects_read_deny_every_way_round_the_door`) keeps each module's `deny` and each
   entry of the list. What the lint cannot see is left to review: a helper of another module that reads
   the disk, called from the read, and a resolver made by `Default::default`. The types-only resolver
   and whether a file is a module are kept per read (`disk::Reading`); outside a read, for the process,
   as before ([bug 0721](./0721-eess-tss-judgement-time-resolution-keeps-disk-caches-for-the-process.md)). The recorded cases and every crate test answered as before.
2. **The fingerprint.** The recorder stamps each path before it is read, with the kernel's stamp
   ([bug 0717](./0717-eess-tss-project-reuse-stamps-a-file-by-its-length-and-time-alone.md)), or
   records its absence; a `stat` answers with its own stamp. A folder the read listed is stamped whole:
   its times move with each entry added, removed or renamed. A folder it only asked about (is it a
   folder, a link along a path) is stamped by its kind, inode and device alone, and each file the read
   probed in it has its own stamp or absence: the times of a busy folder above a project (`/tmp`, a home
   folder) would otherwise let no read be kept, which the first build did under `/tmp` (the review's
   added test, `a_reads_fingerprint_sees_what_resolution_read_outside_the_project`, found it). A read's
   `Fingerprint` holds while every path has the stamp it had and every absent one is still absent, and
   only if no timed stamp changed less than two seconds before the read began and no two parts of the
   read stamped one path differently. The registry hands out the shared read (`shared_of`, `held_read`
   when asked to check) only while its fingerprint holds; a read's tsconfigs are read through the same
   door, so a changed tsconfig, a base it extends, or a file added under `include` is seen without
   reading the tsconfigs again. The views' kept read (`elements_only`'s `KeptRead`) is judged by its
   own fingerprint in place of its files' stamps.

**Not fixed here, recorded.** A link keeps the reads its rules judged across requests and hands them to
later rules unchecked: a rule's selection stays on the old read after any change, though its list is
now fresh ([bug 0720](../0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md),
measured on 1.0.1 while building this, and by the enforcement review on the fix). A resolution at
judgement time keeps its caches for the process
([bug 0721](./0721-eess-tss-judgement-time-resolution-keeps-disk-caches-for-the-process.md)).

**Residuals.**

- A read of a path changed less than two seconds before it began is never kept: right after a build,
  every `getSourceFiles()` and every shared read of a project that reaches the built declaration
  files reads again until two seconds have passed (not measured).
- The two-second rule compares a file's times with this machine's clock: on a network file system
  whose server clock runs behind, a file written just now can look settled (the time of change still
  catches every later change).
- A bind mount or a hard link that names the same inode by another path is one stamp; off Unix the
  stamp is the kind, the length and the time of modification alone (the binding claims Linux and
  macOS only).
- The unused-exports analysis (`Project::exports`) is worked out at judgement time from files outside
  the project; it rides on the read and is not part of the fingerprint.
- The per-read types-only resolver has no test of its own: no fixture this bundle built reached the
  fallback (the enforcement review could not either); decided, recorded here.
- Of the inputs [spike 0714](../../spikes/0714-what-a-projects-file-list-depends-on-and-what-checking-it-costs.md) named, a package's `exports`, a `node_modules` link retargeted and an
  `@types` package added are tested in the engine (the fingerprint sees each), not through
  `getSourceFiles()`: none of them is a file of the project's list.
- The engine's tests share the process's registry: the kept-list test could see its list let go by 32
  parallel reads within one call (not seen; give the bound test a registry of its own if it ever is).
- From the architect review:
  - **Every reuse check stats every path again.** `Fingerprint::holds()` re-stats each path the
    read touched (about three times its files) at each check: `shared_read`, `listed`,
    `held_read(check)` and the views' kept read, several in one rule; 1.2 to 1.7 ms for 774 files,
    seconds for a monorepo of tens of thousands of files under 200 rules. A check once a request,
    as [bug 0720](../0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md)'s build checked the link, is the shape to take for the registry too.
  - **The recorder is dialect-independent.** Apart from `Disk`'s `oxc_resolver` file system,
    `disk.rs` (what a read asked, how, its stamp or absence, the folder rule, the torn flag,
    settled against the read's start) is no eess-ts's: the next dialect that keeps a read (eess-py's
    resolution probes absent paths as importlib's finders do) lifts it into the kernel rather than
    copying it, with a named "untimed" projection of the kernel's `Stamp` in place of the folder
    rule's sentinel values (`modified: None` there means "not timed", to `settled` "never").
  - **The stale-read rule is a candidate for an ADR or a proposal.** A kept read is handed out only
    while every path it depended on, absences included, holds by the kernel's stamp under the
    two-second rule; no disk cache outlives a read unless such a stamp keys it; a read reaches the
    disk through one door the lint gates. It is now derived again in seven records
    ([bug 0712](./0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md) to [bug 0722](../0722-getsourcefiles-hands-out-a-files-old-view-after-it-changed.md)); its Enforcement rows would have mechanisms
    ready (`the_modules_of_a_projects_read_deny_every_way_round_the_door`, the kernel stamp test,
    the TypeScript fresh-process cases).
  - **The workspace's one `disallowed-methods` list is eess-ts's.** A second crate that wants the
    lints for another purpose must keep these entries harmless to it, or split the configuration
    (clippy reads the nearest `clippy.toml` and does not merge); said in `native/clippy.toml`.
- The lint refuses, by construction, every helper that reads round the door on purpose (a read whose
  fingerprint is dropped: `Reading::new`, `tsconfig::read` and `options`, `project::load`,
  `project::automatic_type_files`; the judgement-time resolution, moved to `crate::judging`; `plain()`
  and `disk_text`) at each call in the modules of the read, each legitimate call carrying its own
  `#[expect]`: proved by a build with a call of each from `loading::read_through`, eleven refusals,
  and one from `tsconfig::read_through` (the architect review's F1).
- What a fresh process lists is the list's paths: the host hands out a held file's old view inside a
  fresh list ([bug 0722](../0722-getsourcefiles-hands-out-a-files-old-view-after-it-changed.md), on 1.0.1 already).
- `native-project-read-holds.test.ts`'s oracle runs the built package: run `npm run build` first (CI
  does).

## Verification

- [x] Red first, through `project()` and a rule's `node.getProject().getSourceFiles()`:
      `packages/ts/tests/native-project-read-holds.test.ts`
      `it('after a file created where resolution probed, the next rule and getSourceFiles() list what a fresh process lists')`
      and the same for `a file created where a reference directive probed` (in a folder beside the
      project, which the read never stats), each red on 1.0.1's engine and on the first commit's, green
      on the fix. The fixtures are left two seconds before their first read (one wait for the block),
      so the read is kept, and the list each case expects is pinned beside a fresh process's.
- [x] The tsconfigs: `it("after the tsconfig's include widened, …")` and
      `it('after a tsconfig it extends edited, …')` (green on 1.0.1 too, which read the tsconfigs at each
      call; red with the tsconfigs read round the read's door).
- [x] In the engine: `native/crates/eess-ts-native/src/disk.rs`
      `a_fingerprint_holds_while_every_path_its_read_touched_is_as_it_was`, and
      `native/crates/eess-ts-native/src/loading.rs` `a_projects_list_is_kept_while_its_read_holds` and
      `a_reads_fingerprint_sees_what_resolution_read_outside_the_project`.
- [x] Each guard sabotaged by hand once and seen red:
  - a read round the door (`std::fs::read_to_string`, `Path::exists`, `reader::read`, `disk::plain()`
    without its `expect`, `ResolverGeneric::new` in `project.rs`): each a clippy error;
  - a module's `deny` taken away: `the_modules_of_a_projects_read_deny_every_way_round_the_door` red;
  - the shared read handed out without its fingerprint, and the kept list answered without it: six of
    the then seven TypeScript cases red each time, with
    `a_project_is_shared_while_held_and_read_again_when_a_file_changed` and
    `a_projects_list_is_kept_while_its_read_holds`;
  - an absent path left out of the fingerprint: the two probe cases through `getSourceFiles()` and both
    engine tests red (on the first build only the engine test was, the folders' times catching the
    rest);
  - the time of change left out of the kernel stamp: the engine tests, the kernel's and the
    same-length TypeScript case red;
  - the two-second rule left out: both engine tests red (the TypeScript cases stay green: on Linux the
    time of change catches each of their edits);
  - the tsconfigs read round the door: the include and extends cases, and the file added under the
    include, red.
- [x] The recorded cases unchanged: `cargo test -p eess-ts-native` with `EESS_ROOT` on each commit (445
      tests on the last), and eess-md-native's (162) and the kernel's (286).
- [x] Every answer as the unfixed build's on this repository: `packages/ts`'s `getSourceFiles()` (774
      files, two calls) compared whole, and `arch.rules.ts`, `arch.internal.rules.ts`,
      `spec.rules.ts` and `family.rules.ts` with `--format json` and in the terminal, equal.
- [x] Reviewed by the enforcement and testing personas; their fixes made and their residuals recorded
      above.
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.

Deferred: the link's kept read → [bug 0720](../0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md); judgement-time caches → [bug 0721](./0721-eess-tss-judgement-time-resolution-keeps-disk-caches-for-the-process.md).
