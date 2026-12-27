# Bug 0984: the quality ratchet passes on a report of another commit, and on one whose making failed

## Status

- **State:** Draft
- **Severity:** High. A false green: a gate passes over the drift it is there to catch. It is met where the gate is run by hand, which `CLAUDE.md` asks for before every pull request. CI is not affected, by its `&&` alone.
- **Origin:** self-found · task 42 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), whose head was told green from a duplication report two commits old
- **Reported:** 2026-12-23
- **Scope:** `native/code-quality/run.sh` and its `check.mjs`; `native/code-coverage/run.sh`'s `check` has the same shape

## Symptom

`code-quality/run.sh report` writes `lints.json` and `duplication.json`, and `code-quality/run.sh check` compares whatever is there
with the baseline. Measured, with one source file of 128 duplicated lines copied into a crate after a good report:

| step                                    | says                                                                 | exit |
| --------------------------------------- | -------------------------------------------------------------------- | ---- |
| `report`, then `check`, before the copy | green, 2880 duplicated lines                                         | 0    |
| the file is copied, `check` alone       | green, 2880 duplicated lines                                         | 0    |
| `report` where jscpd is not installed   | `dup: no jscpd at …`                                                 | 1    |
| `check` after that failed `report`      | **green, 2880 duplicated lines**                                     | 0    |
| `report` with jscpd, then `check`       | `eess-kernel-native duplicated lines: 329, up from the baseline 201` | 1    |

The green line names no commit and no time, so nothing in it tells the second row from the first. A worktree that has never made
a report is refused, exit 2; one that made a report once is not refused again.

## Root cause

- `report` runs the lints, then the duplication. Where the second fails, the first is new and the second is the one before, and both
  stay where `check` reads them.
- Neither file says what it was made from, and `check.mjs` asks only that both can be read.

CI runs `report && check` in one step (`.github/workflows/ci.yml`), so a `report` that fails ends the job. That is the shell's, not
the gate's: `report; check` would pass. Whether the cache that the job restores holds an earlier report is not checked.

`code-coverage/run.sh check` reads the last `summary.per-crate.json` in the same way, green on one written by hand. By
reading, its `report` is weaker still: with no profiles collected it says so, exits 0 and leaves the earlier summary.

## Fix

Not built. What a fix must hold, for both ratchets:

- **The report names what it was made from:** the commit, and what differs from it in the working tree under the sources it reads. The
  commit alone is not enough: in the table above no commit was made between the two.
- **`check` refuses a report of another state** (exit 2, as it refuses one that it cannot read), and names both.
- **A `report` that fails leaves no report that can be read:** the old one goes before the first step, not after the last.
- **The green line names the commit**, so that a pasted line can be held against the head it is said of.

## Verification

- [ ] The five steps above: the second and the fourth are refused, and the first and the last say what they say today.
- [ ] A report of one commit, read at the next: refused, with both commits named.
- [ ] The same two for the coverage ratchet, and a `report` with no profiles exits other than 0.
