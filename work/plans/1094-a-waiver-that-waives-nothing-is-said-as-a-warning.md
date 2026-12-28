# Plan 1094: a waiver that waives nothing is said, as a warning

## Status

- **State:** Ready — the decision is [ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)'s (Proposed: decided 2026-12-28 by the coordinator under the owner's
  delegation; the owner may overrule), the measurements are
  [spike 1092](../spikes/1092-what-a-waiver-left-over-a-clean-line-excuses-and-what-saying-so-costs.md)'s, and the code below was read from the tree at `eess-py-next` 7d4440781. Nothing is built.
- **Priority:** High — a green over a violation, excused by a comment written for another
  ([bug 0836](../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md), regraded High on its evidence of 2026-12-28).
- **Effort:** Medium — eleven tasks of an hour or two, in three pull requests.
- **Created:** 2026-12-28
- **Context:** [bug 0836](../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md), met by the adoption of eess-py 1.0.0 in a second Python adopter's project;
  [spike 1092](../spikes/1092-what-a-waiver-left-over-a-clean-line-excuses-and-what-saying-so-costs.md); [bug 0255](../bugs/fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md), whose boundary this reverses.

## Problem

A waiver comment with a reason, left over a line where its rule finds nothing, in a file where that rule has no
finding, is told to nobody. When a violation of that rule later lands on the line, it is waived and the run exits 0.
Measured on eess-py 1.0.0, eess-ts 1.0.7 and eess-md 1.0.6, for the line and the block waiver; through `.check()` the
waived finding is then said by nothing ([spike 1092](../spikes/1092-what-a-waiver-left-over-a-clean-line-excuses-and-what-saying-so-costs.md), with reproductions to paste).

The cause is where the kernel reads waivers. In `native/crates/eess-kernel-native/src/filters.rs`:

```rust
    let mut receipt_kept = ctx.exclusions.is_empty();
    if result.is_empty() {
        return Filtered {
            kept: result,
            waived_by_comment: Vec::new(),
            receipt_kept,
        };
    }
    // …
    let read = read_waivers(session, &result, ctx, source, (flavor, writer));
```

and `read_waivers` names the files to read from the findings alone:

```rust
    let mut files = ScannedFiles::default();
    for v in result {
        files.add(v, flavor);
    }
    read_scanned(session, files.files, ctx, source, (flavor, writer))
```

So a rule with no finding reads no waiver, and a rule with findings reads the waivers of their files only. The same
two steps are written a second time for findings held as columns (`native/crates/eess-kernel-native/src/rows.rs`,
`apply_filters_rows`), and a third time in eess-md's mention commands
([bug 0835](../bugs/0835-eess-md-natives-mention-commands-keep-their-own-copy-of-the-waiver-filters.md)).

## What exists (surveyed 2026-12-28)

- **The door a dialect already answers at.** Every caller of the filters hands the kernel a `WaiverSource`:

  ```rust
  pub trait WaiverSource {
      fn waivers(&mut self, file: &str) -> Waivers;
      fn parse(&mut self, text: &str, file: &str) -> Waivers { … }
  }
  ```

  Nine implementations outside tests: eess-ts's `ProjectWaivers` (`native/crates/eess-ts-native/src/eval.rs`) and its
  `DiskWaivers` (`native/crates/eess-ts-native/src/reader.rs`); eess-md's `CorpusWaivers`
  (`native/crates/eess-md-native/src/builder.rs`), `TextWaivers` (`native/crates/eess-md-native/src/findings.rs`) and
  `Read` (`native/crates/eess-md-native/src/ledger_findings.rs`); eess-py's `HeldWaivers`
  (`native/crates/eess-py-native/src/waivers.rs`); the seam's `GivenWaivers` for a rule a host wrote
  (`native/crates/eess-seam/src/kernel.rs`); the kernel's `DiskWaivers`, which eess-gherkin uses as it is
  (`native/crates/eess-gherkin-native/src/builder.rs`); and eess-mermaid's `NoComments`, which reads none
  (`native/crates/eess-mermaid-native/src/rules.rs`).

- **What each already holds.** eess-ts parses every file's waivers when it reads the project
  (`facts.waivers`, `native/crates/eess-ts-native/src/reader.rs`), so asking for all of them costs a walk of a list.
  eess-py keeps every comment that names `eess-exclude` among a file's facts (`facts.comments`), the same. eess-md
  holds each document's text and parses a file's directives when asked.
- **The finding that is this one's model.** `undocumented_violation_in` (`filters.rs`): a configuration finding at
  the comment's file and line, `bypass_filters: true`, its remedy said in the host's words (`words`), made by
  `undocumented_findings` for the rule the comment names and no other
  ([bug 0815](../bugs/fixed/0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md)).
- **Severity is decided in one function.** `severity_for` (`native/crates/eess-kernel-native/src/violation.rs`):
  "a configuration finding is an error whatever the rule's severity". Every door reads it: `.warn()`'s escalation
  (`execute_warn_receipt`), a preset's kept findings (`warned_kept`), the run's error count.
- **How a warning is shown under a test runner.** `.warn()` writes its findings with `write_warnings`
  (`native/crates/eess-kernel-native/src/terminal.rs`): the terminal's and the JSON form on stderr, GitHub annotations
  of severity `warning` on stdout, and it throws nothing. A test runner shows that output with the test.
- **What `.check()` does with any finding.** `execute_check` throws when the filters keep one, whatever its severity.
- **What a run counts.** A command's run exits by its errors (`left.iter().filter(|v| v.is_error())`,
  `native/crates/eess-kernel-native/src/cli.rs`) and its summary reads `✓ … · N warnings` beside exit 0.
- **The notice this replaces.** `stale_said` writes "Exclusion comment for '…' at …:N suppressed nothing" on stderr,
  for the waivers the scan read. 19 recorded case files hold those words (152 times), in `native/conformance/cases`.
- **Tests and rows there are.** `packages/py/tests/test_waivers.py` (14 tests, one named
  `test_a_waiver_that_waives_nothing_is_the_kernels_notice`); the kernel's tests in `filters.rs`
  (`a_waiver_over_an_unsuppressable_finding_is_refused_not_stale`, `a_reasonless_waiver_is_a_finding_of_the_rule_it_names_only`);
  the sabotage matrix `native/crates/eess-py-native/tests/sabotage.py`, which already holds rows that break
  `filters.rs`; `check:nonvacuity`'s rows `corpus/exclusion-inert` and `corpus/exclusion-inert/no-id`.

## The cost, measured

[Bug 0255](../bugs/fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md) chose silence for cost, so the cost is measured before it is paid (2026-12-28, one search of each text for the
directive's word, the texts already in memory, the best of five):

| Corpus                                                            | Files | Size    | One search of every text | Files that hold the word |
| ----------------------------------------------------------------- | ----- | ------- | ------------------------ | ------------------------ |
| This repository's `work/`, `adr/` and `docs/` (the corpus gate's) | 1,057 | 12.6 MB | 9 ms                     | 92                       |
| The largest Python project of the corpus (by its count of `.py`)  | 6,564 | 70.9 MB | 51 ms                    | 0                        |

The corpus gate takes 6.7 s today. For eess-ts and eess-py the search is not needed at all (the waivers and the
comments are facts of the read). For eess-md it is one search for each rule unless the answer is kept, and 92
documents here are then parsed for directives (most hold the word in prose or in a code block). So eess-md's source
keeps its answer for the corpus, not for the rule. **The budget:** `check:corpus` on this repository grows by no more
than 0.3 s, measured before and after task 6; over that, the task is not done.
(`check:nonvacuity` runs the corpus gate once for each of its corpus rows, so a second there is minutes on CI.)

## Decisions

Each is [ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)'s unless it says "here"; those were decided from the code while writing this plan and can be
overruled.

1. **The dialect answers through `WaiverSource`** (here). The trait gains one method with no default, so each source
   must answer and one that names nothing says why in its own words:

   ```rust
   /// The files the rule's project read that hold a directive, each by the path a finding names it by.
   fn read_files(&mut self) -> Vec<String>;
   ```

   No new argument at any call, and no second mechanism beside the one the family has.

2. **"The files a rule read" are the files of the rule's project** (its handle, its corpus, its feature set), not
   the files its selectors chose (here). A finding names a file of the project, so a waiver in any of them can be
   spent; one that is not is stale whether or not the rule selected its file. It is also the only answer a source can
   give: it is built for a project, not for a rule. The two waivers this repository holds in frozen plans are stale by
   it, which is right: they waive nothing.
3. **One finding, made once, in the kernel.** `stale_waiver_violation`, beside `undocumented_violation_in`, with the
   remedy in the host's words. It replaces the stderr notice wherever it is made: one message for one comment.
4. **A warning that nothing escalates** ([ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) clause 4). The finding carries `bypass_filters` and a mark that
   `severity_for` reads, so that function still decides for every door. At the next major the mark is deleted.
5. **`Filtered` hands the stale findings back beside `kept`,** not in it (here). Each door then does what clause 4
   says: `.check()` and `.violations()` write them with `write_warnings`; `.warn()` writes them with its own; a
   command's run adds them to what it reports and counts.
6. **A reasonless waiver over nothing in a file the scan newly reads is this warning only** ([ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) clause 5).
   The error it gives today in a file where the rule has a finding is not widened to clean files: that would red a
   passing build.
7. **eess-mermaid changes nothing** (here): its source reads no comment today, so no waiver of its rules can be
   spent or stale. Its `read_files` names none, and says so. Whether it should read one is not this plan's.
8. **A rule a host wrote names none in this plan** (here): the seam's `GivenWaivers` is handed the texts of the
   findings' files and no project. It is left out with its home below.
9. **The recorded cases that change are decided answers** under [ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) and
   [bug 0836](../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md), each written by running native in the pull request that changes it; a stock answer is never
   edited (`native/conformance/SCHEMA.md`).

## Pull request 1 — the kernel's scan and finding, and eess-py

Red first with the adopter's reproduction from [bug 0836](../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md), run as written against the released package (it
exits 0 and says nothing), then against a wheel of the tree.

- **Task 1 — the red tests.** In `packages/py/tests/test_waivers.py`, through `eess check` and through `.check()`:
  case A (a waiver over nothing, in a file where the rule has no finding) is a warning that names the file and the
  line, and the exit code is 0; case B (a violation then on that line) is waived, exit 0, with the suppression listed
  and the comment no longer warned of; the block waiver the same. In the kernel's tests: the same two over a source
  that names its files.
- **Task 2 — the kernel.** `read_files` on the trait; in `apply_filters_with` the scan of a rule with an id reads the
  findings' files and then the source's, each once, and runs for a rule with no finding left; each waiver of the
  rule's id that is not spent and not refused becomes `stale_waiver_violation` in `Filtered.stale`; `stale_said` keeps
  the refused notice alone. The same in `apply_filters_rows`. `severity_for` and the mark. The doors: `execute_check`,
  `execute_warn_receipt`, the `violations` door, and the run's report (`finish_run`). A test that counts parses: a file
  the source does not name is not parsed.
- **Task 3 — eess-py.** `HeldWaivers::read_files`: the project's files whose facts hold a comment. The words of the
  finding in Python's form (`# eess-exclude`). `test_a_waiver_that_waives_nothing_is_the_kernels_notice` is rewritten
  for the finding, with the reason in its docstring.
- **Task 4 — the rows, and the decided answers this pull request moves.** Sabotage rows in
  `native/crates/eess-py-native/tests/sabotage.py`: "the return for a rule with no finding put back" (the kernel) and
  "eess-py's source names no file"; each must turn task 1's tests red. The recorded cases of the kernel and of eess-py
  that change, decided.

Files: `native/crates/eess-kernel-native/src/filters.rs`, `rows.rs`, `violation.rs`, `terminal.rs`, `cli.rs`,
`words.rs`; every `WaiverSource` (each other dialect's `read_files` names none in this pull request, with a comment
naming the task that fills it, so the tree compiles and no other dialect's answer moves);
`native/crates/eess-py-native/src/waivers.rs`; `packages/py/tests/test_waivers.py`; the sabotage matrix; changesets.

## Pull request 2 — the other dialects

- **Task 5 — eess-ts.** `ProjectWaivers::read_files`: the project's files whose `facts.waivers` hold an exclusion.
  A recorded rule case for A and B, through `eess-ts check` and through `.check()`; its sabotage row.
- **Task 6 — eess-md.** `CorpusWaivers`, `TextWaivers` and `Read`: the documents whose text holds the word, kept for
  the corpus. The mention commands' own copy does the same or is brought onto the kernel's
  ([bug 0835](../bugs/0835-eess-md-natives-mention-commands-keep-their-own-copy-of-the-waiver-filters.md) says which). Recorded cases, a sabotage row, and the budget above measured.
- **Task 7 — eess-gherkin.** A source that names the feature set's files. A recorded case and a row.
- **Task 8 — the decided answers.** The 19 case files that hold the stale notice, and those where stock said nothing
  and native now warns: each decided, by record. The count of answers that moved is written into this plan.
- **Task 9 — the non-vacuity fixture.** `corpus/exclusion-inert` asserts the finding where it asserted the notice, and
  one new row: a waiver over nothing in a clean document must be warned of.

## Pull request 3 — this repository's own, the pages, the close

- **Task 10 — this repository's gates stay quiet.** The two waivers that waive nothing are removed
  (`work/plans/completed/0058-markdown-dialect-eess-md.md` line 349,
  `work/plans/completed/0060-full-coverage-dogfooding.md` line 230). The three accidental directives in records
  ([bug 0855](../bugs/0855-a-waiver-after-another-instruction-in-a-comment-is-dropped-in-silence.md), two on one line; [bug 0668](../bugs/fixed/0668-a-ts-file-is-masked-as-tsx-and-a-waiver-after-a-generic-arrow-is-lost.md), one) are put in code so they are not read as directives. Then every
  gate is run once and read: a warning of this kind that is left is either a third stale waiver or a false one, and a
  false one is a Draft bug with its case ([ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)'s two-runs and shared-id cases are measured here, on this
  repository). `scripts/lib/waivers-load-bearing.test.mjs` is kept: it also fails for a waiver of an id no gate runs,
  which this finding does not say.
- **Task 11 — the pages and the close.** `docs/violation-reporting.md`: the paragraph that ends "Directives are only
  read in files that already produced a violation, so a sanction sitting in a clean file is not reported (and costs
  nothing)" becomes: a waiver that waives nothing is a warning of the rule it names, wherever the rule's project read
  the file, and an error from the next major release; the "Out of reach" item says the same in place of "eess prints
  which directive suppressed nothing". `docs/python.md`, beside "A comment that waives a finding still waives it":
  one sentence, "A comment that waives nothing is warned of, with its file and line: remove it with the fix." That
  page is being corrected on `fix-eess-py-pages`; the sentence is added after that branch is merged, never beside it.
  `docs/markdown.md` where it describes the notice. The changesets. [Bug 0836](../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md): its second and third boxes are
  disposed (the third as "a warning from the first run, and still waived until the major: [ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)"), its first box
  (an id no rule holds) stays, and the record stays open for it. [ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)'s rows from `pending` to `gated`, each with
  its test. This plan to `completed/`.

## What each door shows, before and after

| Door                                     | Today, case A | After, case A                                                                     | After, case B                                 |
| ---------------------------------------- | ------------- | --------------------------------------------------------------------------------- | --------------------------------------------- |
| `eess check`, `eess-ts check` (terminal) | nothing       | the finding, as a warning; `✓ … · 1 warning`; exit 0                              | as today: waived, the suppression listed      |
| the same, `--format json`                | nothing       | in `violations` with `severity: "warn"`; `summary.warnings` 1, `summary.errors` 0 | as today: `commentSuppressed`                 |
| the same, `--format github`              | nothing       | a `warning` annotation at the comment's file and line                             | as today                                      |
| `.check()` under a test runner           | nothing       | written on stderr as `.warn()` writes a warning; no throw                         | passes; nothing said of the waived finding \* |
| `.warn()`                                | nothing       | written with the rule's warnings; no throw                                        | the same \*                                   |
| `.violations()`                          | `[]`          | `[]`, and the warning written on stderr                                           | `[]` \*                                       |

\* That `.check()` says nothing of a finding a comment waived is [bug 0537](../bugs/0537-eess-md-alone-has-no-run-level-services.md)'s, and stays there.

## Breaking, by RELEASING.md's words

Not breaking as built: no passing build goes red. No exit code, no throw and no `.violations()` array changes
([ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) clause 4, each with a test). What an adopter sees is new output: a warning in a report that had none, and a
`warning` annotation in a pull request. A run whose caller fails on any output on stderr, or on any annotation, is
changed by it; the changeset says so in those words, under no Breaking marker. The stale notice's text on stderr goes
(it is replaced by the finding), which a test that reads stderr for those words would see: the changeset names it.
`@nielspeter/eess-binding` and eess-py take a `minor`; each package whose tests or pages change is named.

## Test inventory

- `packages/py/tests/test_waivers.py`: case A and B for the line and the block waiver, through `eess check` and
  `.check()`; a waiver with no reason over nothing in a clean file is the warning and not an error; the finding under
  `--baseline` (not held back) and under `.excluding()` (not removed); a waiver over the stale finding's own line does
  not waive it.
- Kernel (`filters.rs`, `rows.rs`, `terminal.rs`): the scan reads the source's files once; a file not named is not
  parsed; a refused waiver stays refused; a rule with no id is told as today; `severity_for` leaves the mark a
  warning under `.warn()` and in a preset; `.check()` does not throw for it and writes it in each format.
- eess-ts, eess-md, eess-gherkin: a recorded rule case each for A and B; eess-ts under `--changed` (the finding is
  kept in a file the diff does not name).
- Sabotage rows: the kernel's one, and one for each of eess-py, eess-ts, eess-md and eess-gherkin.
- `check:nonvacuity`: `corpus/exclusion-inert` and the new row.

## Out of scope

- **The error.** It is the next major release's, by a release decision ([ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) clause 4).
- **`.excluding()`.** [Spike 0386](../spikes/0386-strings-that-name-code.md)'s ruling.
- **A waiver of an id no rule of the run holds.** [Bug 0836](../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md)'s first box.
- **A waiver bound to the identity of what it waived.** A proposal, after [plan 0346](./0346-a-finding-is-identified-by-the-code-it-matched.md).
- **A rule a host wrote** (the seam's `GivenWaivers`): a Draft bug is recorded in task 2 with what a host would have
  to hand in.
- **What `.check()` says of a waived finding.** [Bug 0537](../bugs/0537-eess-md-alone-has-no-run-level-services.md).
- **Whether eess-mermaid reads a waiver at all.** Its source reads none today
  ([bug 0422](../bugs/0422-a-waiver-does-not-silence-an-md-mermaid-finding.md) is a neighbouring case, in the crossvalidate presets); looked up among the records in task 7, and a
  Draft bug if none holds it.

## Progress

- [ ] Pull request 1 — tasks 1 to 4: the kernel's scan and finding, and eess-py
- [ ] Pull request 2 — tasks 5 to 9: eess-ts, eess-md, eess-gherkin, the decided answers, the fixture
- [ ] Pull request 3 — tasks 10 and 11: this repository's own waivers, the pages, the close
