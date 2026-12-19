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

The decided way, with one owner, as the reviews of #399 settled it
([bug 0832](./0832-a-first-host-read-misses-a-change-made-just-after-the-host-began.md); the first build compared the
disk against a time and missed a path gone, a folder made and a link retargeted before the engine first stamped them).
The host still derives in Python ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)),
and stamps each path before it reads it, as the kernel's door does: a `_roots.Read` keeps, for each path it read,
probed or listed, how it asked it and the stamp it took (`_roots.stamp`, the kernel's `Stamp` in `os.stat`'s fields;
absent ones too), and when the derivation began. Before each rule the
host sends the stamps in a new operation of the kernel's, `derived` (`native/conformance/eess-plan-1.schema.json`), and the engine judges
them by the kernel's rule for a read (`eess_kernel::door::Fingerprint::seen`, then `holds()`): each stamp against the
disk as it is, the racily-clean rule against the derivation's start. The engine keeps nothing, so no record it lost or
never had is taken as unchanged.

The roots are held by their own stamps
([bug 0831](./0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md)) and derived again where
they do not hold, where the project's folder resolves elsewhere, wherever the engine cannot be asked (a name that is
not UTF-8, a binding without the op), and for every rule where a `testpaths` `**` glob crosses a link. The
interpreter's environment is not held across rules: its reading runs code no stamp can bound, so it is read again for
each rule, once in a run of `eess check` ([bug 0832](./0832-a-first-host-read-misses-a-change-made-just-after-the-host-began.md)'s narrowing). A derivation lists each folder of its collection
walk and its member globs once. What is still not stamped is
[bug 0833](../0833-what-eess-pys-held-derivations-still-do-not-stamp.md).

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
- The reviews' reproductions, each red first through `rule.check()` on a held `Project` against a fresh one, and green
  after: see [bug 0832](./0832-a-first-host-read-misses-a-change-made-just-after-the-host-began.md).
- The engine's side: `derived.rs`'s tests (what the host saw holds until a path it stamped changes, by each kind of
  change; never from a young stamp; never torn; a derivation that is not one refused by name) and the kernel's
  `what_a_host_saw_holds_by_the_doors_own_rule`.
- The trial's 13 rules, one `eess check`, same findings (3 of 13 rules failing, 3 violations), `binding-quick` wheels of
  `df6b2909` and of this branch: three alternating rounds after a warm run, CPU 0.73–0.81 s before and 0.42–0.65 s
  after (load 8.8–9.7 on 12 cores); the first run after each install, cold, 1.58 s and 2.42 s. Timed before the member
  globs followed the listings, which only removes listings. The cold gap was the roots derived again with the environment, [bug 0831](./0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md), measured there and again in [bug 0832](./0832-a-first-host-read-misses-a-change-made-just-after-the-host-began.md).
