# Bug 0794: five sabotage rows of eess-py name text its judge no longer has

## Status

- **State:** Draft
- **Severity:** Low. No verdict is wrong, and CI does not run the matrix. But a run of these rows (`tests/sabotage.py`) stops on
  them, and until they name the code again they guard nothing.
- **Origin:** self-found · merging `eess-py` (pull request #393, `685c854f`) into the branch of
  [bug 0792](./fixed/0792-a-cycle-s-cause-at-a-file-is-said-among-all-and-not-of-the-file-alone.md), 2026-12-18
- **Reported:** 2026-12-18

## Symptom

Each row of `native/crates/eess-py-native/tests/sabotage.py` replaces one text that must be in its file exactly once. On `eess-py`
at `685c854f`, before any merge, five rows of `src/judge.rs` find their text there no time at all:

- "targets: said of a project with no Python" (`if !project.source_empty() {` and what follows)
- "imports: what the rule cannot judge passed over" (`judged.causes.push(Undecided {` with `file: file.file.clone(),`)
- "calls: a name that is not known passes" (`Names::Open(why) => judged.causes.push(Undecided {` with `file: file.file.clone(),`)
- "runs: every run judges every file" (`elements.retain(|element| run.holds(&element.file.absolute));`)
- "runs: what a run says of the rule is said again" (`if !(violation.file.is_empty() && violations[..said_before].contains(&violation)) {`)

## Reproduction

Count each row's text in its file, as the matrix does before it runs a row: the other 822 rows find theirs once.

## Root cause

Not looked into. [Bug 0788](./fixed/0788-eess-py-names-a-findings-file-from-the-working-directory.md)'s change (`329a384a`) has a finding name its file by its absolute path, and rewrote these lines of
`judge.rs`; the rows still name them as they were.

## Fix

Not designed: each row names the line as it is now, and is seen red once.

## Verification

- [ ] Each of the five rows finds its text once
- [ ] Each is red when run
