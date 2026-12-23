# Bug 0950: eess-md passes over a folder that cannot be read

## Status

- **State:** Draft — reproduced on eess-md 1.0.4 with this branch's engine, 2026-12-23; no red test, not fixed.
- **Severity:** Medium — **false green**: every rule passes over the documents in the folder, and nothing says
  so. Uncommon: a folder the user of the run may not list. The engine before 1.0 did the same.
- **Origin:** self-found · by a reviewer of eess-py, who compared the dialects over such a folder. It is, for
  a folder, what [bug 0910](./fixed/0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md) was for a file.
- **Reported:** 2026-12-23

## Symptom

`docs/locked/bad.md` has no title, and the rule is
`docs(corpus({ roots: ['docs/**'] })).should().satisfy(haveTitle())`, run with `eess-ts check`:

| what may not be read                    | the run                     |
| --------------------------------------- | --------------------------- |
| nothing                                 | the finding, exit 1         |
| the folder (`chmod 000`)                | **`✓ … 0 failing`, exit 0** |
| the folder, stock 8595143               | **`✓ … 0 failing`, exit 0** |
| the folder may be listed, its files not | `EACCES`, named, exit 1     |
| the document (`chmod 000`)              | `EACCES`, named, exit 1     |

## Reproduction

The rule above; `chmod 000 docs/locked` before the run and `chmod 755` after it. Not as root, who lists any
folder.

## Root cause

`walk_into` (`native/crates/eess-kernel-native/src/file_walk.rs`), under `walk_files`, returns with nothing where
a folder's listing fails. Every caller of `walk_files` has the same gap; only `corpus()` was measured. eess-ts has
its own walk and its own record:
[bug 0951](./0951-eess-ts-passes-over-a-folder-under-include-that-cannot-be-read.md).

## Fix

Not decided. eess-py, which is not released, already reports such a folder and is the way to follow: its walk
(`walk_marked`, in the kernel on its branch) hands back each folder it could not read, with the error, beside
the files. A rule whose path filters may select something in that folder then gets one finding that nothing
suppresses, ``the folder `app/locked` cannot be read (…), and the rule may select what it holds``, and a rule
that cannot reach the folder is not affected
([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)).

To settle: the walk starts at the working directory, so it also meets folders under no root of the corpus, a
database's data folder for one. Only a folder a root may reach can count.

## Verification

- [ ] Red test written first, through the built CLI: a folder under a corpus root that may not be listed. As
      root it says so and does not pass by it.
- [ ] A folder outside every root that may not be listed stays green.
