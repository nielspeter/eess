# Bug 0716: eess-ts's shared project read stays stale after a change only resolution sees

## Status

- **State:** Fixed — 2026-12-14, on `fix/0716-0705-project-fingerprint`: every disk read of a project's
  read goes through one recorder, and the shared read is handed out only while the fingerprint the
  recorder took still holds.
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

[Spike 0714](../../spikes/0714-what-a-projects-file-list-depends-on-and-what-checking-it-costs.md)'s design, built in two commits.

1. **One recorder, no change in behaviour.** `native/crates/eess-ts-native/src/disk.rs` is the one door
   of a project's read to the disk: the tsconfig read and its include walk, module resolution (the
   resolver's file system, `disk::Disk`), the type directives, the reference directives and the reader
   each ask through a `Door`, which records every path asked. The modules of the read (`tsconfig`,
   `project` and its parts, `loading`) carry `#![cfg_attr(not(test), deny(clippy::disallowed_methods,
clippy::disallowed_types))]`, and `native/clippy.toml` names what they may not call: `std::fs`'s
   reads, `Path`'s disk probes, `FileSystemOs`, `ResolverGeneric::new`, `reader::read` and
   `reader::source_text`, and the door outside any read, `disk::plain()`, whose every use there carries
   an `#[expect(…, reason = …)]` saying why it is outside a read (a rule's judgement, a project the host
   holds). The lint is allowed everywhere else (`[workspace.lints.clippy]`). The types-only resolver
   and whether a file is a module are kept per read (`disk::Reading`); outside a read, for the process,
   as before. The recorded cases and every crate test answered as before.
2. **The fingerprint.** The recorder stamps each path before it is read, with the kernel's stamp
   ([bug 0717](./0717-eess-tss-project-reuse-stamps-a-file-by-its-length-and-time-alone.md)), or
   records its absence; a `stat` answers with its own stamp, a listed folder is stamped as a path. A
   read's `Fingerprint` holds while every path has the stamp it had and every absent one is still
   absent, and only if no stamp changed less than two seconds before the read began. The registry
   hands out the shared read (`shared_of`, `held_read` when asked to check) only while its fingerprint
   holds; a read's tsconfigs are read through the same door, so a changed tsconfig or a file added
   under `include` is seen without reading the tsconfigs again. The views' kept read
   (`elements_only`'s `KeptRead`) is judged by its own fingerprint in place of its files' stamps.

**Not fixed here, recorded.** A link keeps the reads its rules judged across requests and hands them to
later rules unchecked: a rule's selection stays on the old read after any change, though its list is
now fresh ([bug 0719](../0719-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md),
measured on 1.0.1 while building this).

**Residuals.** A read of a path changed less than two seconds before it began is never kept: right
after a build, every `getSourceFiles()` and every shared read of a project that reaches the built
declaration files reads again until two seconds have passed (not measured). A bind mount or a hard
link that names the same inode by another path is one stamp. A cache of the unused-exports analysis
(`Project::exports`) is computed at judgement time from files outside the project; it rides on the
read and is not part of the fingerprint.

## Verification

- [x] Red first, through `project()` and a rule's `node.getProject().getSourceFiles()`:
      `packages/ts/tests/native-project-read-holds.test.ts`
      `it('after a file created where resolution probed, the next rule and getSourceFiles() list what a fresh process lists')`,
      red on 1.0.1's engine and on the first commit's, green on the fix; the fixture is left two
      seconds before its first read (one wait for the block), so the read is kept, and only the
      fingerprint can see the change. The same for a file created where a reference directive probed
      (`it('after a file created where a reference directive probed, the next rule and getSourceFiles() list what a fresh process lists')`).
- [x] In the engine: `native/crates/eess-ts-native/src/disk.rs`
      `a_fingerprint_holds_while_every_path_its_read_touched_is_as_it_was` and
      `native/crates/eess-ts-native/src/loading.rs` `a_projects_list_is_kept_while_its_read_holds`.
- [x] Each guard sabotaged by hand once and seen red: a read round the door (`std::fs::read_to_string`,
      `Path::exists`, `reader::read`, `disk::plain()` without its `expect`, `ResolverGeneric::new` in
      `project.rs`: each a clippy error); the shared read handed out without its fingerprint (six of
      the seven TypeScript cases and `a_project_is_shared_while_held_and_read_again_when_a_file_changed`
      red); an absent path left out of the fingerprint (`a_fingerprint_holds_while_every_path_its_read_touched_is_as_it_was`
      red; no project-level case went red, because each folder a probe is in is stamped too, and an
      entry created in it moves the folder's times); the two-second rule left out (both engine tests
      red; the TypeScript cases stay green, since on Linux the time of change catches each of their
      edits).
- [x] The recorded cases unchanged: `cargo test -p eess-ts-native` with `EESS_ROOT` on each commit
      (442 tests on the second), and eess-md-native's and the kernel's tests.
- [x] Every answer as the unfixed build's on this repository: `packages/ts`'s `getSourceFiles()` (774
      files, two calls) compared whole, and `arch.rules.ts`, `arch.internal.rules.ts`,
      `spec.rules.ts` and `family.rules.ts` with `--format json` and in the terminal, equal.
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.

Deferred: the link's kept read → [bug 0719](../0719-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md).
