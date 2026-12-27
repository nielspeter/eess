# Bug 0988: the sabotage matrix of eess-py is one list every branch appends to

## Status

- **State:** Draft
- **Severity:** Low — no row is lost by it: the cost is a merge settled by hand where two branches add rows at one place.
- **Origin:** self-found · measuring where the open branches of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) conflict, 2026-12-23
- **Reported:** 2026-12-23
- **Scope:** `native/crates/eess-py-native/tests/sabotage.py`, its `ROWS`.

## Symptom

`ROWS` in `native/crates/eess-py-native/tests/sabotage.py` is one list of 1568 rows in one file, and a branch that adds a rule to the engine
adds its rows to it, often at the end. Measured on 2026-12-23 by trial merges between the 11 branch heads then ahead of `eess-py`, 55
pairs: the file conflicted in 47. In 32 of them the only conflict was the hand-written `FLOOR`, which is derived since (the pull request
that files this record); in the other 15 the rows themselves, or the list of files in the module's first lines, conflicted.

## Reproduction

```
git merge-tree --write-tree --name-only <a branch that appends rows> <another that appends rows>
```

names `sabotage.py`, with both branches' rows between the conflict's marks at the end of `ROWS`.

## Root cause

One list, in one file, for 61 source files. Two additions at one place in one file conflict, whatever they add.

## Fix

Not built. A file of rows for each source file (`tests/sabotage/judge.py` and so on, read in sorted order into the one `ROWS` that
`--check` and the run read) puts two branches' rows in different files unless they break the same source file, and those branches meet in
that source file anyway (`judge.rs` conflicted in 18 of the 55 pairs). The move rewrites about 1650 lines that every open branch has added
to, so it is done at a moment when few branches are open, in a pull request of its own that changes no row: `--check`'s comparison with
the merge base names every row that the move would lose. That comparison reads the base's rows by running the base's one file
(`rows_at`): once the rows are in several files it must read each of them from the base's tree, not from the checkout, or it
compares the tree with itself (the enforcement review of this pull request, its B2). Until then: a row goes beside the rows of its topic, not at the end of the list.

## Verification

- [ ] `--check` on the moved matrix: every row of the merge base held, the same number of rows, each source file broken by a row.
- [ ] Two branches that each add a row for a different source file merge with no conflict in the matrix.
