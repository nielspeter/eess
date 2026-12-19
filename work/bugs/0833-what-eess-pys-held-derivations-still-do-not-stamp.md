# Bug 0833: what eess-py's held derivations still do not stamp

## Status

- **State:** Draft. Each item below was found by the reviews of #399 and is not fixed there; none is measured as a
  false green except where it says so.
- **Severity:** Medium. Each can leave a `Project` kept across a change (a notebook, a persistent test process) judging
  on roots or an environment a fresh `Project` would not derive. `eess check` and an ordinary pytest run start a fresh
  process and derive them afresh.
- **Origin:** self-found. The architecture and enforcement reviews of #399 (bugs
  [0797](./fixed/0797-the-python-hosts-derived-roots-and-runs-are-kept-unchecked.md) and
  [0832](./fixed/0832-a-first-host-read-misses-a-change-made-just-after-the-host-began.md)), their "record" items.
- **Reported:** 2026-12-19

## Symptom

Since [bug 0832](./fixed/0832-a-first-host-read-misses-a-change-made-just-after-the-host-began.md), eess-py's host stamps each path it derives the roots and an environment from, and the engine compares
the stamps with the disk before each rule. These are not held that way:

1. ~~**`Rule.request()` hands out roots without asking.**~~ Fixed in #399: `request()` asks `fresh()` first, and every
   verdict is judged from it (the enforcement review's re-check, its N2).
2. **The interpreter itself is no input.** An interpreter upgraded in place (`sys.executable` the same path) changes
   `version_info` and the standard library's names; nothing stamped changes. (The architecture review's F5, its last
   line.) The README says to call `project.clear()` after such an upgrade.
3. **A recursive glob through a link.** `glob.iglob(recursive=True)` (pytest's `testpaths`), and `Path.glob` for a
   workspace member pattern with `**`, can follow a link to a folder; `_globbed` stamps the link itself and its target,
   but lists no folder under it, so a tests folder made under the link's target is not told. Both the held and the
   fresh answer were red in the reproduction (fresh refused: the walk follows no link). (The enforcement review's P10.)
4. **A `testpaths` glob lists its folders twice.** `_starts` stamps the folders a glob reads through the derivation's
   listings, then `glob.iglob` lists them again. "Each folder once" holds for the collection walk and the workspace
   member globs, not for `testpaths` globs.
5. **The member globs off POSIX.** The part-by-part glob matches by `fnmatch.fnmatchcase`, as pathlib does on POSIX;
   `WindowsPath.glob` matches without letter case. eess-py claims no Windows build yet. (The architecture review's R5.)
6. **A test writes into the test interpreter's own site folder.** `packages/py/tests/test_held_reads.py`'s `.pth`
   tests write a `.pth` file into `site.getsitepackages()[0]`, which concurrent tests sharing the venv then read.
   (The architecture review's R4.)

7. **A path whose name is not UTF-8 makes every rule derive again.** It cannot be named to the engine, so `derived` is
   declined and the host derives again, correctly but at a cost, for every rule. (The architecture review's re-check,
   F1.)
8. **The host's `stamp()` is a second implementation of the kernel's `Stamp::of`.** Needed by construction (the host
   reads, so it stamps); a mismatch fails safe, deriving again. The count tests show the two agree on Linux; on macOS or
   Windows, if eess-py claims them, they should run there first. (The re-check, N4.)
9. **The environment is stamped after the interpreter read it.** Sound by argument (a change after the derivation began
   is too young to vouch for, a `.pth` removed moves its folder's listing), not by the door's invariant; stamping inside
   the interpreter's script would make it the invariant. (The re-check, N5.)

10. **`sabotage.py --check` without its self-check.** Dropping the call to `self_check()` leaves `--check` green; a
    second-order guard, with `dead_rows` itself intact (the enforcement review's re-check). Not about the derivations,
    recorded here with the review's other residuals.

## Reproduction

Item 3: `review-399-probes/probes.py p10_testpaths_glob_through_a_link` of the enforcement review. Items 1, 2, 4, 5
and 6: by reading the code named in each.

## Root cause

Each is a path or a call the host derives from without stamping it, or a door that serves the derivations without
asking.

## Fix

Not designed. Item 1: check where the derivations are served (`Project.roots()` and `environment()`), or make
`request()` private. Item 2: stamp `sys.executable` (followed) with the environment. Item 3: stamp what `iglob`
follows, or glob through the derivation's own listings as the member globs do (which also closes item 4). Item 5: with a
Windows claim. Item 6: an interpreter whose site folder the test owns.

## Verification

- [ ] Each item red first through `rule.check()` on a held `Project` against a fresh one, where it can be.
