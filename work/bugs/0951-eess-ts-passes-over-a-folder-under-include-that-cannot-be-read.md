# Bug 0951: eess-ts passes over a folder under `include` that cannot be read

## Status

- **State:** Draft — reproduced on this branch's engine, 2026-12-23; no red test, not fixed.
- **Severity:** Medium — **false green**, and one the engine before 1.0 did not have: every rule passes over the
  folder's code, and nothing says so. Uncommon: a folder the user of the run may not list.
- **Origin:** self-found · beside
  [bug 0950](./0950-eess-md-passes-over-a-folder-that-cannot-be-read.md), which a reviewer of eess-py found.
  [bug 0910](./fixed/0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md) noted it and left it out, because `tsc` passes over such a folder too.
- **Reported:** 2026-12-23

## Symptom

`src/locked/bad.ts` calls `eval`, the tsconfig is `{ "include": ["src"] }`, and the rule is
`functions(p).should().notContain(call('eval'))`:

| what may not be read                    | eess-ts                     | stock 8595143                     | `tsc`            |
| --------------------------------------- | --------------------------- | --------------------------------- | ---------------- |
| nothing                                 | the finding, exit 1         | the finding, exit 1               | exit 0           |
| the folder (`chmod 000`)                | **`✓ … 0 failing`, exit 0** | `EACCES … scandir`, named, exit 1 | exit 0           |
| the folder may be listed, its files not | refused, named, exit 1      | passed over, exit 0               | `TS6053`, exit 2 |
| the same, and the file one folder down  | **`✓ … 0 failing`, exit 0** | `EACCES … scandir`, named, exit 1 | exit 0           |

## Reproduction

The rule above; `chmod 000 src/locked` before the run and `chmod 755` after it. Not as root, who lists any
folder.

## Root cause

`walk` (`native/crates/eess-ts-native/src/tsconfig.rs`), the include walk, returns with nothing where a folder's
listing fails. [bug 0910](./fixed/0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md)'s fix does not reach it: it refuses a file the project holds and
cannot read, and here the walk lists none.

The table's last row is the same walk: in a folder that may be listed and not entered (`chmod 444`) nothing says
which entries are folders, so each is taken for a file, and `inner`, which has no source extension, is dropped
with what it holds. Both came with the native engine, as
[bug 0910](./fixed/0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md) did.

## Fix

Not decided. That `tsc` accepts such a project is no reason to pass over it, as was decided for
[bug 0945](./fixed/0945-a-file-only-an-import-reaches-is-passed-over-when-it-cannot-be-read.md). Two ways:

- refuse the project, as stock did, and as this engine does for a file;
- report it to the rules that may reach the folder. eess-py, which is not released, already reports such a folder and is the way to follow: its walk
  (`walk_marked`, in the kernel on its branch) hands back each folder it could not read, with the error, beside
  the files. A rule whose path filters may select something in that folder then gets one finding that nothing
  suppresses, ``the folder `app/locked` cannot be read (…), and the rule may select what it holds``, and a rule
  that cannot reach the folder is not affected
  ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)).

To settle: a folder the tsconfig excludes, `node_modules` for one, must stay as it is.

## Verification

- [ ] Red test written first, through the built CLI: a folder under `include` that may not be listed. As root
      it says so and does not pass by it.
- [ ] The same for a subfolder of a folder that may be listed and not entered.
- [ ] An excluded folder that may not be listed stays green.
