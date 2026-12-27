# Bug 0798: the kernel's `walk_files` lists round any door

## Status

- **State:** Draft — found by the architecture review of the pull request of
  [plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md) (its F3).
- **Severity:** Low — no read that is kept uses it today: eess-crossvalidate (`files.rs`) and the
  kernel's probe (`kernel_probe`) call it, each fresh for its run. It is a way round the door that the lint now names, not a stale
  answer.
- **Origin:** self-found · the architecture review of [plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md)'s pull request
- **Reported:** 2026-12-18

## Symptom

`eess_kernel::file_walk::walk_files` (`native/crates/eess-kernel-native/src/file_walk.rs`) lists each
folder with `std::fs::read_dir` and sorts it with its own byte-order sort (`listed_sorted`), beside the
marked walk, which [plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md) put on a `Lister` (the kernel's door, or a read that keeps its listings)
and whose door sorts its listing the same way (`Door::list`). So the kernel holds two walks, one of them
unguarded, and two copies of the sort. `native/clippy.toml` now names `walk_files` for the modules of a
dialect's read, so none of them can call it unannounced.

## Reproduction

Read `file_walk.rs`: `walk_into` calls `std::fs::read_dir`; `walk_marked` lists through its `Lister`.

## Root cause

[Plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md) moved the marked walk onto the door and left the stock walk, which no kept read used, as it
was.

## Fix

Give `walk_files` a `Lister` as `walk_marked` has one (the plain door for a caller that keeps nothing),
with the stock walk's own rules kept (a folder that cannot be read is passed over), and one sort, the
door's; then take `walk_files` off the lint's list.

## Verification

The kernel's walk tests and recorded cases (`walkFiles`) and eess-crossvalidate's recorded cases unchanged; a test that
the walk asks its folders through the `Lister` it is given.
