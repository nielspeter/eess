# Bug 0797: the Python host's derived roots and runs are kept unchecked

## Status

- **State:** Fixed — 2026-12-19, on `eess-py-host-door`. Found as below: the double listing measured by
  [spike 0786](../../spikes/0786-how-eess-py-reads-each-file-once-through-the-familys-door.md); the held
  roots and environment found by the architecture review of the pull request of
  [plan 0795](../../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md) (its F5),
  and reproduced as two false greens by its enforcement review (its B2).
- **Severity:** High — a false green, measured, in a long-lived process only. The engine's read of a
  project is now checked against the disk for each rule
  ([bug 0796](./0796-eess-pys-held-project-is-handed-out-after-its-files-changed.md)), but the
  roots, the runs and the interpreter's environment the host derived are kept by the `Project` until
  `clear()`. `eess check` and an ordinary pytest run each start a fresh process, so each derives them
  afresh; only a process that lives across a change and keeps the same `Project` (a notebook, a
  persistent test process, an IDE's runner that stays up) meets the stale case. There it answers green
  where a fresh `Project` answers red after a `.pth` file is removed from `site-packages`, or after a
  workspace member's source root (`[tool.uv.build-backend] module-root`) is changed. Beside it, a cost:
  the host lists each folder once for each run that collects it.
- **Origin:** self-found · [spike 0786](../../spikes/0786-how-eess-py-reads-each-file-once-through-the-familys-door.md),
  the architecture review of [plan 0795](../../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md)'s pull request
- **Reported:** 2026-12-18

## Symptom

1. **Kept unchecked.** `Project.roots()` (`packages/py/src/eess_py/_runtime.py`) derives the roots and
   runs once (`_roots.roots`) and keeps them until `clear()`, and `Project.environment()` keeps the
   interpreter's environment (its path as the `.pth` files make it) the same way. They come from `pyproject.toml`,
   `setup.cfg`, `pytest.ini`, the members' globs and the collection walk, which adds a root for each
   collected test file's base folder (`_roots.py`, `_collected` and `_basedir`). Nothing checks them
   against the disk. The engine is consistent with them (the roots are part of what a held read is
   kept by), so it answers for the roots it was sent, which are no longer the project's.
2. **Listed twice.** The host's emulation of pytest's collection walks each run's start folders with
   its own `iterdir`, so a folder that two runs collect is listed twice: on a workspace of three members
   with `runs="members"`, `strace` by thread showed the host's thread listing each of the fixture's 14
   folders twice, the engine's once.

## Reproduction

The listing: [spike 0786](../../spikes/0786-how-eess-py-reads-each-file-once-through-the-familys-door.md)'s
`test_reads_once.py` (inotify counts 41 listings of 14 folders, the engine's thread 14).

The enforcement review of [plan 0795](../../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md)'s pull request, at fb94bcdb, through `rule.check()` on a held
`Project` against a fresh `project()`, each settled before and after the change:

| change                                                                                                                                                   | before | held      | fresh                                                                          |
| -------------------------------------------------------------------------------------------------------------------------------------------------------- | ------ | --------- | ------------------------------------------------------------------------------ |
| a `.pth` removed from `site-packages` (an editable install undone); `app/a.py: import extprobe2`, the module in the `.pth`'s folder                      | green  | **green** | red: "what `import extprobe2` imports is not known"                            |
| a workspace member's `[tool.uv.build-backend] module-root` changed from `src` to `lib` (`runs="members"`; alpha does not import `packages/gamma/lib/**`) | green  | **green** | red: "`import gamma` imports `gamma` (`packages/gamma/lib/gamma/__init__.py`)" |

## Root cause

The host's derivation of the roots is a read of the disk ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) puts it in the host) with no record
of what it read, so nothing can say it no longer holds; and each run's collection is walked on its own.

## Fix

Decided 2026-12-18: the family's way, as a piece of its own after [plan 0795](../../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md)'s pull request merges. The
host reads what it derives the roots and the environment from (the manifests, the pytest
configuration, the folders it walks, the `.pth` files' folders) through the engine's door, over the
seam, so the derivation is part of the engine's read and checked with it; no cache of the host's own.
Rejected: deriving both again for every rule, which was measured at 47 ms for the roots and 19 ms for
the environment on the twenty-member trial (load 9 on 12 cores), about 0.86 s more for its 13-rule
`eess check`, against the 1.0 s it takes, to cover a case only a long-lived process meets. One change closes both: either the host asks the engine's door for its listings and file
reads through the seam, so the derivation is part of the engine's read and checked with it (one owner,
the family's mechanism), or the host derives the roots again for each check. Not a fingerprint of the
host's own: that would be a parallel cache beside the kernel's
([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) places the derivation, not
its keeping).

### Built

The decided way, with one owner. The host still derives in Python
([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)), and records what each derivation
read: a `_roots.Read` names the files it read or probed and the folders it listed, and the time it began (each disk
call of `_roots.py` goes through its helpers; the environment's script names the site folders it listed, their `.pth`
files and `pyvenv.cfg`). It keeps names only, no stamp and no answer, so it is no cache. Before each rule the host sends
them in a new seam op, `derived` (`native/conformance/eess-plan-1.schema.json`), and the engine answers whether they hold:

- the first time, it reads each named path through the kernel's door in a read begun at the time the derivation began
  (`eess_kernel::door::Reading::begun_at`, and eess-py's `disk::Reading::begun_at` over it), and the derivation holds
  unless a path changed after it began (`changed_since_begun`, the door's own rule: a stamp later than the start, or
  a read torn);
- after that, the read is kept in a `BoundedMap` of the seam's state (`eess_py_native::derived::HostReads`, 16 MB), and
  checked as every held read is (`holds()`).

Where it does not hold, the host forgets its roots and environments and derives them again. A derivation lists each
folder once: its listings are kept for the derivation, and a workspace's member globs follow those listings part by
part where they name no `**`.

## Verification

- Red first, through `rule.check()` on a held `Project` against a fresh one (`packages/py/tests/test_held_reads.py`),
  on this branch's wheel with `Project.fresh()` made a no-op: `test_a_pth_file_removed_between_two_checks_is_read_again`
  (held green, fresh "what `import eessprobe…` imports is not known") and
  `test_a_members_module_root_changed_between_two_checks_is_read_again` (held green, fresh "`import gamma` imports
  `gamma` (`packages/gamma/lib/gamma/__init__.py`)"); both green with it.
- The listings: `test_roots.py`'s `test_a_derivation_lists_each_folder_once` (members named one by one, a glob over
  them, a nested member two runs collect), red with the member globs on `Path.glob` and red with the derivation's
  listings not kept; on the twenty-member trial, one derivation with `runs="members"` lists 204 folders 204 times,
  where `df6b2909` listed them 353 times (112 folders more than once, the project's folder 21 times).
- The engine's side: `derived.rs`'s tests (a read holds until a path it read changes, by each kind of change; a
  derivation that is not one is refused by name) and the kernel's
  `a_read_begun_at_a_past_time_tells_what_changed_after_it`.
- The trial's 13 rules, one `eess check`, same findings (3 of 13 rules failing, 3 violations), `binding-quick` wheels of
  `df6b2909` and of this branch: three alternating rounds after a warm run, CPU 0.73–0.81 s before and 0.42–0.65 s
  after (load 8.8–9.7 on 12 cores); the first run after each install, cold, 1.58 s and 2.42 s. Timed before the member
  globs followed the listings, which only removes listings.
