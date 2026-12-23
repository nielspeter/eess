# Bug 0958: a refused project is read again for each rule

## Status

- **State:** Draft — measured on this branch's engine, 2026-12-23; not fixed.
- **Severity:** Low — time only, and only in a run that fails: every answer is right. A project that is not
  refused is read once.
- **Origin:** self-found · measured while fixing
  [bug 0910](./fixed/0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md). It was so for every
  refused project before that. It shows now, because a file that cannot be read is found only after the
  whole tree is read.
- **Reported:** 2026-12-23

## Symptom

One project of 3,450 files, every rule over the same `project()`:

| rules | every file can be read | one file cannot |
| ----- | ---------------------- | --------------- |
| 1     | 2.3 s                  | 2.6 s           |
| 40    | 5.4 s                  | **60.7 s**      |

## Reproduction

A large project, `chmod 000` on one of its files, and a rule file with 40 rules over it, run by
`eess-ts check`. Not as root, who reads any file.

## Root cause

`shared_read` (`native/crates/eess-ts-native/src/loading.rs`) keeps a project that was read, for the next rule
that asks. A refusal it hands to the one who asked and forgets, so the next rule reads the tree again.

## Fix

Not decided. Keep the refusal as the project is kept. What it needs is partly there: `read_through` returns a
fingerprint for a refused read too, and it holds the stamp of each path the read touched, the unread file's among
them. Two things to settle:

- **a kept refusal must end when its cause does**, in a watch above all. On Unix the stamp holds the time of
  change, which a `chmod` moves. Off Unix it does not, and there a file made readable again could stay refused.
  A permission can also change with no stamp of the file changing: that of a folder above it, or the user's
  groups.
- **what holds it.** A kept project is dropped when no rule holds it; no rule holds a refusal.

## Verification

- [ ] A count of reads: 40 rules over a refused project read it once.
- [ ] Red test written first: after a refusal, the file is made readable and the same process asks again; it is
      judged, not refused.
