# Bug 0739: the marked walk passes over an entry it cannot read

## Status

- **State:** Draft — found by reading; not reproduced, as no fixture can make a folder entry whose
  kind cannot be read.
- **Severity:** Low — rare (an entry `read_dir` lists but whose `DirEntry` or kind then fails); where
  it happens, a Python file is neither walked nor reported, and a left-out count is too low.
- **Origin:** self-found · the architecture, testing and enforcement reviews of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s tasks 30 to 32
- **Reported:** 2026-12-15

## Symptom

`eess_kernel::file_walk::walk_marked` promises that what it does not walk is "reported in
`not_walked`, never passed over". Its listing, `listed_sorted` (`native/crates/eess-kernel-native/src/file_walk.rs`), drops an entry whose `DirEntry` fails
(`.flatten()`) or whose `file_type()` fails, and an entry that is neither a file, a folder nor a link
is dropped too. eess-py's count of the `.py` files in a folder left out (`python_files_in`,
`native/crates/eess-py-native/src/project.rs`) counts through a marked walk and ignores what it could not read, so a
disclosed count can be too low.

Since the fixes of the trial on a workspace ([plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)), the names that something of the project's could be
imported by come from that walk too, where they came from a reading of their own that stopped at such an entry: an
import nothing holds is settled though the entry passed over may bear its name.

`listed_sorted` is also `walk_files`' listing, where passing over is stock's behaviour (a directory
that cannot be read is passed over), so the fix must not change `walk_files`.

## Reproduction

Not yet: a `DirEntry` whose kind cannot be read needs a file system that fails `lstat` after
`readdir` (a FUSE fixture, or a race). A unit test can hand the walk a listing.

## Root cause

The marked walk reuses the stock walk's listing, whose contract is to pass over what it cannot read.

## Fix

Give `walk_marked` its own listing that reports such an entry as `NotWalked::Unreadable`; have
`python_files_in` say when its count is partial (or refuse, as an unreadable folder does).

## Verification

- [ ] Red test written first.
- [ ] `walk_files`' recorded cases unchanged.

Deferred: none
