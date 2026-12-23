# Bug 0968: where the working folder is gone, most of eess says Python's own error

## Status

- **State:** Draft
- **Severity:** Low — loud, and no verdict: the call raises where it is written. It names nothing of eess's and no remedy.
- **Origin:** self-found · beside F1 of the second look at [bug 0965](./fixed/0965-an-eess-py-rule-follows-the-process-to-another-folder.md)'s fix
- **Reported:** 2026-12-23

## Symptom

In a process whose working folder was deleted under it, `corpus(roots=["docs/**"])` raises `FileNotFoundError: [Errno 2] No such file or directory`. So does `.check()` of an eess-md
rule written before. `project()` is refused by name since [bug 0965](./fixed/0965-an-eess-py-rule-follows-the-process-to-another-folder.md)'s branch (`no-working-directory`), as the engine refuses a request that names no folder.

## Root cause

A request says the folder its paths are read from, and each hook asks Python for it bare: `os.getcwd()` in `packages/md/python/src/eess_md/_runtime.py`, and in
`packages/core/python/src/eess/_engine.py`, `_kernels()`, which writes every request of the kernel's own.

## Fix

One function of `eess.internal` that gives the folder or refuses by that name, asked by every hook and by `_kernels()`, and `project()`'s own sentence in it.

## Verification

- [ ] Red first: `corpus()`, and the `.check()` of a rule over a corpus read before, each in a process whose folder is gone.
