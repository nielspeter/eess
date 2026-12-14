# Bug 0717: eess-ts's project reuse stamps a file by its length and time alone

## Status

- **State:** Fixed — 2026-12-14, on `fix/0716-0705-project-fingerprint`: eess-ts and eess-md stamp a
  path with the kernel's one stamp (`eess_kernel::stamp::Stamp`), git's stat set with the two-second
  rule, and eess-ts stamps every path a project's read touched, not its listed files alone.
- **Severity:** Medium — a same-length edit within the file system's time grain, or one that puts the
  time of modification back, kept a project read that no longer held (the stale-read class the review of
  [bug 0712](./0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md)
  measured for eess-md).
- **Origin:** self-found · architect review of [bug 0712](./0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md) (2026-12-14).
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

## Symptom

eess-ts reused a project's read while each listed file's length and time of modification were as they
were (`loading::stamps`): no time of change, inode or device, and no "racily clean" rule. Reproduced
through `@nielspeter/eess-ts` on 1.0.1's engine: a rule ran over a project, `src/a.ts` was edited to
import `../lib/x` in place of `../lib/b` (the same length) and its time of modification put back; the
next rule's `getProject().getSourceFiles()` and the caller's `getSourceFiles()` listed `lib/b.ts`, a
fresh process `lib/x.ts`.

## Root cause

The family stamped files four ways: eess-ts's project reuse (length and time of modification), the
seam's working directory (`resolved`, device and inode), the watch's plan state, and eess-md's kept
outside files ([bug 0712](./0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md): length, both times, inode and device, and the two-second rule). Only
the last was git's stat set.

## Fix

eess-md's stamp moved to the kernel, `native/crates/eess-kernel-native/src/stamp.rs`: a path's kind,
length, times of modification and of change, inode and device (off Unix the kind, the length and the
time of modification), and `settled`, the two-second rule from the later of the two times. eess-md's
`Stamp::Disk` holds it. eess-ts's project reuse is
[bug 0716](./0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md)'s
fingerprint, which stamps every path the read touched with it; `loading::stamps` is gone.

**Left as they are.** The seam's working directory (the device and inode of a folder it enters) and the
watch's plan state: neither keeps a read of a file's text, so neither is this stale-read class.

## Verification

- [x] Red first, through `project()` and a rule's `node.getProject().getSourceFiles()`:
      `packages/ts/tests/native-project-read-holds.test.ts`
      `it('a project file edited at the same length, its time put back, is seen by the next rule')`,
      red on 1.0.1's engine and on the first commit's (the fixture left two seconds before its first
      read, one wait for its block), green on the fix.
- [x] In the engine: `native/crates/eess-ts-native/src/loading.rs`
      `a_projects_list_is_kept_while_its_read_holds` (its last step, the same edit) and
      `native/crates/eess-ts-native/src/disk.rs`
      `a_fingerprint_holds_while_every_path_its_read_touched_is_as_it_was`. Sabotaged by hand: the time
      of change left out of the kernel stamp, and both, the kernel's own test and the TypeScript case
      went red.
- [x] The stamp itself: `native/crates/eess-kernel-native/src/stamp.rs`
      `a_stamp_changed_less_than_two_seconds_ago_is_not_settled`; eess-md-native's tests (162) and
      eess-md's suite pass on the kernel stamp.
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.

Deferred: none
