# Bug 0722: no test sends a held file's second version through the seam

## Status

- **State:** Draft — found by the testing review of [bug 0718](./fixed/0718-the-kernels-trim-grown-leaves-its-invariant-to-each-caller.md)'s fix, 2026-12-14.
- **Severity:** Low — the replacement is tested in the engine's unit tests and nothing is known to be
  wrong; a regression in how the seam hands a new version to the handle would go unseen.
- **Origin:** self-found · testing review of [bug 0718](./fixed/0718-the-kernels-trim-grown-leaves-its-invariant-to-each-caller.md) (2026-12-14).
- **Reported:** 2026-12-14

## Symptom

None today. A file edited in memory is sent to eess-ts's handle in a new version, which replaces the
one kept ([bug 0703](./fixed/0703-eess-ts-sends-a-nodes-whole-file-with-every-call-about-it.md)). The
replacement and its trim are tested only below the seam, in `HeldFiles`' unit tests
(`native/crates/eess-ts-native/src/called/files.rs`): the seam's held-file tests
(`native/crates/eess-seam/tests/seam/held_files.rs`) send only version 1 of each file, and `HeldFiles`
counts no walks, so no eess-ts test shows a handle skipping its walk again after one that a
replacement forced ([bug 0699](./fixed/0699-an-eess-md-link-walks-every-parse-it-keeps-after-every-request.md)'s
saving, for the held files). The kernel's tests of `BoundedMap` cover the skip
(`native/crates/eess-kernel-native/src/bounded.rs`).

## Fix

A seam test that sends a file's version 1, then version 2 with another text, is answered on the new
text, and is answered `heldMissing` for version 1 named without its text; and a walk count on
`HeldFiles` with a test that calls after a replacement bring no walk.

## Verification

- [ ] The seam test and the walk-count test, each red under one sabotage.

Deferred: none
