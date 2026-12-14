# Bug 0717: eess-ts's project reuse stamps a file by its length and time alone

## Status

- **State:** Draft — found by the architect review of [bug 0712](./fixed/0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md)'s fix, 2026-12-14.
- **Severity:** Medium — a same-length edit within the file system's time grain, or one that puts the
  time of modification back, keeps a project read that no longer holds (the stale-read class the review of
  [bug 0712](./fixed/0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md)
  measured for eess-md).
- **Origin:** self-found · architect review of [bug 0712](./fixed/0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md) (2026-12-14).
- **Reported:** 2026-12-14

## Symptom

Not reproduced yet. eess-ts reuses a project's read while each listed file's length and time of
modification are as they were (`loading::stamps`, `native/crates/eess-ts-native/src/loading.rs:258`): no
time of change, inode or device, and no "racily clean" rule.

## Root cause

The family stamps files four ways: eess-ts's project reuse (length and time of modification), the
seam's working directory (`resolved`, device and inode), the watch's plan state, and eess-md's kept
outside files ([bug 0712](./fixed/0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md): length, both times, inode and device, and the two-second rule). Only
the last is git's stat set.

## Fix

One stamp in the kernel (`eess_kernel`), the one [bug 0712](./fixed/0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md) built, used by each; with
[bug 0716](./0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md)'s
recorder for eess-ts.

## Verification

- [ ] Red first: a project file edited at the same length with its time of modification put back is
      read again by the next rule.

Deferred: none
