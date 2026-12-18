# Bug 0797: the Python host's derived roots and runs are kept unchecked

## Status

- **State:** Draft — the double listing measured by
  [spike 0786](../spikes/0786-how-eess-py-reads-each-file-once-through-the-familys-door.md); the held
  roots and environment found by the architecture review of the pull request of
  [plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md) (its F5),
  and reproduced as two false greens by its enforcement review (its B2). Not fixed by [plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md), which
  reads the engine's side only; how to fix it is a decision (below).
- **Severity:** High — a false green, measured. The engine's read of a project is now checked against
  the disk for each rule ([bug 0796](./fixed/0796-eess-pys-held-project-is-handed-out-after-its-files-changed.md)),
  but the roots, the runs and the interpreter's environment the host derived are kept until
  `Project.clear()`. A long-lived process (pytest's loop modes, an IDE, a watch) judges with the old ones
  after a `.pth` file is removed or a member's source root is changed, and answers green where a fresh
  `Project` answers red. Beside it, a cost: the host lists each folder once for each run that collects
  it.
- **Origin:** self-found · [spike 0786](../spikes/0786-how-eess-py-reads-each-file-once-through-the-familys-door.md),
  the architecture review of [plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md)'s pull request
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

The listing: [spike 0786](../spikes/0786-how-eess-py-reads-each-file-once-through-the-familys-door.md)'s
`test_reads_once.py` (inotify counts 41 listings of 14 folders, the engine's thread 14).

The enforcement review of [plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md)'s pull request, at fb94bcdb, through `rule.check()` on a held
`Project` against a fresh `project()`, each settled before and after the change:

| change                                                                                                                                                   | before | held      | fresh                                                                          |
| -------------------------------------------------------------------------------------------------------------------------------------------------------- | ------ | --------- | ------------------------------------------------------------------------------ |
| a `.pth` removed from `site-packages` (an editable install undone); `app/a.py: import extprobe2`, the module in the `.pth`'s folder                      | green  | **green** | red: "what `import extprobe2` imports is not known"                            |
| a workspace member's `[tool.uv.build-backend] module-root` changed from `src` to `lib` (`runs="members"`; alpha does not import `packages/gamma/lib/**`) | green  | **green** | red: "`import gamma` imports `gamma` (`packages/gamma/lib/gamma/__init__.py`)" |

## Root cause

The host's derivation of the roots is a read of the disk ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) puts it in the host) with no record
of what it read, so nothing can say it no longer holds; and each run's collection is walked on its own.

## Fix

Not decided; the choice is the owner's, measured: deriving the roots took 47 ms and the environment
19 ms on the twenty-member trial (load 9 on 12 cores), so deriving both again for every rule would add
about 0.86 s to its 13-rule `eess check`, against the 1.0 s it takes. One change closes both: either the host asks the engine's door for its listings and file
reads through the seam, so the derivation is part of the engine's read and checked with it (one owner,
the family's mechanism), or the host derives the roots again for each check. Not a fingerprint of the
host's own: that would be a parallel cache beside the kernel's
([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) places the derivation, not
its keeping).

## Verification

Red first through `rule.check()`: the held `Project` against a fresh one after a test folder is added,
and a count of the host's listings on a project of several members and runs, each folder once.
