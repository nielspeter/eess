# Bug 0794: five sabotage rows of eess-py name text its judge no longer has

## Status

- **State:** Fixed — 2026-12-18, on the branch `eess-py-flakes`: each of the five rows names the code that now does its job, and each is red; none was removed, for no job is gone.
- **Severity:** Low. No verdict is wrong, and CI does not run the matrix. But a run of these rows (`tests/sabotage.py`) stops on
  them, and until they name the code again they guard nothing.
- **Origin:** self-found · merging `eess-py` (pull request #393, `685c854f`) into the branch of
  [bug 0792](./0792-a-cycle-s-cause-at-a-file-is-said-among-all-and-not-of-the-file-alone.md), 2026-12-18
- **Reported:** 2026-12-18 · **Fixed:** 2026-12-18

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

[Bug 0788](./0788-eess-py-names-a-findings-file-from-the-working-directory.md)'s change (`329a384a`) has a finding name its file by its absolute path, and rewrote these lines of
`judge.rs`; the rows still name them as they were. The runs moved too: each run now selects what it owns or collects
(`Ran::owns`, `Ran::collects`), where it kept what it holds.

## Fix

Each job is still done; each row names where:

- "targets: said of a project with no Python": `if !project.source_empty()`, one level deeper, in the loop over the runs.
- "imports: what the rule cannot judge passed over": the push of the cause, whose file is now `file.named()`.
- "calls: a name that is not known passes": `Names::Open(why)`, whose cause's file is now `file.named()`.
- "runs: every run judges every file": the filter of `select` that keeps a run's own files and those it collects; taken out, each run
  judges every file.
- "runs: what an earlier run said is said again", renamed from "what a run says of the rule is said again": a violation an earlier run
  said is said once now of a file two runs collect as well as of the rule, so the row names the whole of it.

## Verification

- [x] Each of the five rows finds its text once, and so does each of the 827 rows of the matrix.
- [x] Each is red when run (6m37s, the copy built cold): one by the verdicts written by hand, three by the crate's own tests of `judge.rs`,
      and the last by `one_request_equals_the_runs_asked_one_by_one` (76 rule cases differ).

Deferred: none
