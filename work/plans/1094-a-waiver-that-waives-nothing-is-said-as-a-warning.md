# Plan 1094: a waiver that waives nothing is said, as a warning

## Status

- **State:** Ready — the decision is [ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)'s (Proposed: decided 2026-12-28 by the coordinator under the owner's
  delegation; the owner may overrule), the measurements are
  [spike 1092](../spikes/1092-what-a-waiver-left-over-a-clean-line-excuses-and-what-saying-so-costs.md)'s and this plan's, and the code below was read from the tree at `eess-py-next` 93147be94.
  Revised 2026-12-28 after an architect's and an enforcement review. Nothing is built. **Pull request 1 is merged
  only when [ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) is Accepted** (the owner has read it): its decided answers name that ADR as their record.
- **Priority:** High — a green over a violation, excused by a comment written for another
  ([bug 0836](../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md), regraded High on its evidence of 2026-12-28).
- **Effort:** Medium — eleven tasks of an hour or two, in three pull requests. **No release is cut between pull
  requests 1 and 2**: after the first, eess-py says the finding in clean files and the other dialects only where they
  said the notice, which is an honest state of a branch and not one to ship.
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

- **The door a source already answers at.** Every caller of the filters hands the kernel a `WaiverSource`:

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
  (`native/crates/eess-py-native/src/waivers.rs`); the seam's `GivenWaivers`
  (`native/crates/eess-seam/src/kernel.rs`); the kernel's `DiskWaivers`, which eess-gherkin's native builder
  (`native/crates/eess-gherkin-native/src/builder.rs`) and the kernel's own `terminal::violations` use as it is; and
  eess-mermaid's `NoComments`, which reads none (`native/crates/eess-mermaid-native/src/rules.rs`).

- **Two ways a rule reaches the filters, by host.** A rule judged whole by a native engine ends in that engine's
  source (eess-py's `terminal_answer`, eess-ts's `evaluate`, eess-md's `violations`). On the Node host a builder that
  ends in the kernel's `TerminalBuilder` (every dialect's but eess-ts's, which has its own) hands its receipt to the
  seam instead (`terminalRequest` in `packages/core/src/native-seam.ts`: `op: 'terminal'`, with the realm's registry of
  texts, [ADR-024](../../adr/024-a-claimed-files-waivers-are-read-from-its-registered-text.md)), and there the source is `GivenWaivers`: the registered text of a finding's file, else the disk.
  The request names no file of a project today. **So eess-md on Node, the door the spike measured, is answered by
  `GivenWaivers` and not by `CorpusWaivers`**; read, and confirmed by task 6's first red test before anything is
  built on it. eess-crossvalidate's bindings end in the kernel's `terminal::violations`
  (`native/crates/eess-crossvalidate-native/src/corr.rs`), with the kernel's `DiskWaivers`.
- **What each holds.** eess-ts parses every file's waivers when it reads the project (`facts.waivers`), so naming them
  is a walk of a list. eess-py keeps every comment that names `eess-exclude` among a file's facts (`facts.comments`),
  the same. eess-md holds each document's text and parses a file's directives when asked; its corpus registers its
  texts for the Node host (`registerSourceText`, `packages/md/src/corpus.ts`).
- **The word has one owner already.** `parse_classified` returns at once for a text that does not hold
  `eess-exclude` (`native/crates/eess-kernel-native/src/exclusion_comments.rs`). No source needs a test of its own.
- **The receipt.** `CollectResult { violations, evidence }`, its `Evidence` holding `examined` and its declarations
  (`native/crates/eess-kernel-native/src/collect_result.rs`); on Node an `ArchViolation[]` carrying them as its own
  properties (`collectResult`, `packages/core/src/collect-result.ts`); merged by `merge_collect_results` and
  `mergeCollectResults` alone ([ADR-014](../../adr/014-the-emitter-refuses-a-verdict-without-evidence.md) §7).
- **The channel a run already has.** A waived finding is recorded on the session
  (`record_comment_suppression_in`) and the run's report reads it (`comment_suppressions()`, the `commentSuppressed`
  of a JSON document). A rule file's own terminal under a command's run leaves its report to the run
  (`callerAggregates()`, [ADR-008](../../adr/008-caller-owns-reporting.md)'s amendment of 2026-08-22).
- **`bypassFilters` means "an error that rides the throw".** `severity_for`
  (`native/crates/eess-kernel-native/src/violation.rs`): "a configuration finding is an error whatever the rule's
  severity". The flag is read that way in the kernel's baseline, diff, dedupe, rule-file and report code, and on the
  hosts in `packages/core/src/unsuppressable.ts`, `report.ts`, `preset-dispatch.ts`, `packages/ts/src/core/check-all.ts`
  and `execute-rule.ts`, and each Python `_steps.py`.
- **How a warning is shown under a test runner, measured 2026-12-28** on the released packages with today's notice
  for an exclusion that matched nothing, beside a passing `.check()`: under pytest 9.2.0 through `rules_test()` it is in
  the warnings summary, with the test's file and line, and counted ("1 passed, 1 warning"), because the Python host
  turns what the kernel writes beside a verdict that passed into an `ArchWarning` (`_write`,
  `packages/core/python/src/eess/_runtime.py`); under vitest 4.1.12 the line is printed with the passing test.
- **The notice this replaces.** `stale_said` writes "Exclusion comment for '…' at …:N suppressed nothing" on stderr,
  for the waivers the scan read. 19 recorded case files hold those words (152 times), in `native/conformance/cases`:
  3 the kernel's, the rest eess-ts's, the gates', the host's and crossvalidate's.
- **Tests and rows there are.** `packages/py/tests/test_waivers.py` (14 tests, one named
  `test_a_waiver_that_waives_nothing_is_the_kernels_notice`); the kernel's tests in `filters.rs`
  (`a_waiver_over_an_unsuppressable_finding_is_refused_not_stale`, `a_reasonless_waiver_is_a_finding_of_the_rule_it_names_only`);
  the sabotage matrix `native/crates/eess-py-native/tests/sabotage.py`, which already holds rows that break
  `filters.rs`; eess-md's `native/crates/eess-md-native/src/sabotage.rs`; `check:nonvacuity`'s rows
  `corpus/exclusion-inert` and `corpus/exclusion-inert/no-id`.

## The cost, measured

[Bug 0255](../bugs/fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md) chose silence for cost, so the cost is measured before it is paid (2026-12-28, one search of each text for the
directive's word, the texts already in memory, the best of five; a search in Python, not the built scan):

| Corpus                                                            | Files | Size    | One search of every text | Files that hold the word |
| ----------------------------------------------------------------- | ----- | ------- | ------------------------ | ------------------------ |
| This repository's `work/`, `adr/` and `docs/` (the corpus gate's) | 1,057 | 12.6 MB | 9 ms                     | 92                       |
| The largest Python project of the corpus (by its count of `.py`)  | 6,564 | 70.9 MB | 51 ms                    | 0                        |

The corpus gate takes 6.7 s today. For eess-ts and eess-py no search is needed (the waivers and the comments are facts
of the read). For eess-md, 92 documents here hold the word (most in prose or in a code block) and are parsed for
directives. **The budget:** `check:corpus` on this repository grows by no more than 0.3 s for the whole run, measured
before and after task 6. It holds for a run and not for a rule only if eess-md keeps, for the corpus, both the list of
files and each file's parse; task 6 says so.
(`check:nonvacuity` runs the corpus gate once for each of its corpus rows, so a second there is minutes on CI.)

## Decisions

Each is [ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)'s unless it says "here"; those were decided from the code while writing this plan and can be
overruled.

1. **A source answers with a type** (here, for [ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) clause 2). The trait gains one method with no default:

   ```rust
   /// The files of the rule's project that may hold a directive, each by the path a finding names it by,
   /// or why this source names none.
   fn read_files(&mut self) -> ReadFiles;

   pub enum ReadFiles {
       Named(Vec<String>),
       NamesNone(NamesNone),
   }
   pub enum NamesNone {
       /// The dialect reads no waiver comment, so none can be spent or stale (eess-mermaid).
       ReadsNoComment,
       /// The source was handed findings and no project (a rule built by hand; a binding of eess-crossvalidate).
       HandedNoProject,
       /// Not built yet: pull request 1 only. Deleted in pull request 2, so a source left on it does not compile.
       NotBuilt,
   }
   ```

   In pull request 1 the method has a default that answers `NamesNone(NotBuilt)`, so a source not yet built says so
   without a stub of its own; pull request 2 deletes the default with the variant, and from then a source that does
   not answer does not compile.

   `Named(vec![])` says "my project holds no file with a directive", and is a different value from each reason. No
   new argument at any call, and no second mechanism beside the one the family has.

2. **"The files a rule read" are the files of the rule's project** (its handle, its corpus, its feature set), not
   the files its selectors chose (here). A waiver in a file the rule does not select today waives the day a selector
   widens or the file is unfrozen, and a source is built for a project, not for a rule. They are the project's own
   files: for eess-ts, the files the project loaded that are not under a `node_modules` folder (a dependency's
   sources are not the adopter's to edit); task 5 pins that with a case.
3. **On the Node host the builder says its files** (here). A dialect's builder that ends in the kernel's
   `TerminalBuilder` hands the files of its project in what it already hands the kernel for a terminal (the filter
   context, beside the emptiness fact [ADR-013](../../adr/013-the-kernel-takes-the-fact-not-the-project.md) put there); `terminalRequest` sends them; `GivenWaivers` answers
   `Named` with them and looks each up as [ADR-024](../../adr/024-a-claimed-files-waivers-are-read-from-its-registered-text.md) says (its registered text, never the disk for a claimed path). A
   request that names none is `HandedNoProject`: [bug 1105](../bugs/1105-a-rule-whose-builder-names-no-files-is-not-told-of-a-waiver-that-waives-nothing.md).
4. **One finding, made once, in the kernel.** `stale_waiver_violation`, beside `undocumented_violation_in`, the only
   constructor of it. Its message names the three ways ([ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) clause 1), in the host's words: "This waiver waives
   nothing: `<id>` has no finding under it. Either the finding it was written for is gone, or the comment is no longer
   on the line above it, or `<id>` does not judge this file." Its remedy: "Remove the comment; or, if it is one line
   away from what it is to waive, move it. Nothing else removes this warning. It is an error from eess-binding 2."
   It replaces the stderr notice wherever it is made: one message for one comment.
5. **The finding is of this kind by where it is carried, and carries no flag** (here, for [ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) clauses 3 and 4).
   `Filtered` hands the stale findings back beside `kept`; the terminal puts them on the receipt as its own
   `stale_waivers`, beside the evidence and not inside it (`staleWaivers` across the seam and on the Node receipt, a
   property beside `examined`). **It does not ride the evidence's gate:** today a terminal drops the evidence
   whenever a filter made a new array (`evidence.filter(|_| same)` in `execute_check` and `execute_warn_receipt`;
   `same` is false with any `.excluding()`, a baseline or a diff), and `stale_waivers` is handed back and written
   there all the same. It is written by the kernel's constructor of a receipt and carried by its merge, which joins the parts' lists and drops a comment
   said twice by one rule. That place is the mark: it crosses the seam as that key, in both directions, and nothing
   on the finding itself says "soften me". Before the major the finding has `severity: "warn"` and no
   `bypassFilters`, so `severity_for` is not changed and none of the sites that read the flag meets it. A finding
   with `bypassFilters` in the array is an error after any round trip, as today (a test). A host that writes its own
   finding into the property gets it written as a warning; a host can already leave a finding out of its own array,
   so nothing new is given away.
6. **Unsuppressable by construction** (here, for clause 3). The stale findings are made after the rule's exclusions
   and waivers have run, and are never handed to `.excluding()`, to the waivers, to the baseline's `filterNew` or to
   the diff's `filterToChanged`: `finish_run` adds them to what it writes after its filters, and `eess baseline`
   writes no entry for one. Each of the four has a test, and each test has its filter present and removing a finding
   (an `.excluding()` pattern that matches one, a baseline that holds one, a diff that leaves one out), and reads the
   two places the property could be lost: the receipt at `.violations()` and what `.check()` writes, on both hosts.
7. **Who writes it** ([ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) clause 4). `.violations()` and `report: 'return'`: nobody; the receipt holds it.
   `.check()`, `.warn()`, `reportViolations` and `finishPreset`: the kernel's `write_warnings`, in the caller's
   format, with no throw for it (`reportViolations` and `finishPreset` in pull request 2: no receipt that holds the
   property reaches them before a source they serve answers). Under a command's run (`callerAggregates()`): the terminal records them on the
   session, as a waived finding is recorded, and the run's report holds each once, in `violations` with
   `severity: "warn"` for JSON, as a `warning` annotation for github, and counted in the summary's warnings.
8. **A reasonless waiver over nothing in a file the scan newly reads is this warning only** ([ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) clause 5).
   The error it gives today in a file where the rule has a finding is not widened to clean files: that would red a
   passing build.
9. **A refused lookup of a source-named file adds nothing** ([ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) clause 2). `read_scanned` makes a refusal
   finding of `Lookup::Finding` and of `Waivers::Refused` today, for a violating file; for a file only the source
   named, it makes none and reads no disk.
10. **The error is held by a test** ([ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) clause 4). In the kernel, the comparison is a function of a version string (`stale_waiver_still_warns(version) -> Result`): `1.x` passes, `2.0.0` fails, and
    a version that cannot be parsed fails; each of the three is a test, so the check is seen to go red before the day
    it is needed. One more test hands it the version read from `packages/binding/package.json`, and a file it cannot
    read or a version it cannot find there is a failure, not a pass. Its message names
    [ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) and says the two-runs case is decided first. The version pull request of that major is red until both.
11. **The recorded cases that change are decided answers** under [ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) and
    [bug 0836](../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md), each written by running native in the pull request that changes the engine; a stock answer is
    never edited (`native/conformance/SCHEMA.md`).
12. **In pull request 1 a source that names no file keeps today's notice** (here; decided 2026-12-28 by the builder
    while building, for the second of the two ways the architect's review offered and against the first, which the
    coordinator had chosen: the coordinator may overrule it). The finding replaces the notice where the source answers
    `Named`, which in pull request 1 is eess-py's alone. So no other dialect's recorded answer moves in pull request 1,
    and the 19 case files that hold the notice are decided in pull request 2, when their sources answer and the
    notice is deleted. Why: replacing the notice for every source puts the finding on the receipts of every dialect on
    the Node host at once, and that host's receipt, its emitters and eess-ts's own terminal do not carry the property
    until pull request 2 builds them; pull request 1 would then be both. It is one branch in `stale_said` (`made`),
    and a sabotage row holds it.

## Pull request 1 — the kernel's scan and finding, and eess-py

Red first with the adopter's reproduction from [bug 0836](../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md), run as written against the released package (it
exits 0 and says nothing), then against a wheel of the tree.

- **Task 1 — the red tests.** In `packages/py/tests/test_waivers.py`:
  - case A through `eess check` (each format) and through `.check()`: the finding names the file and the line, the
    exit code is 0, nothing is thrown; `.violations()` hands back an empty list whose receipt holds it, and writes
    nothing;
  - **case A with two clean files, one of which the rule's selectors do not choose**: both comments are said;
  - case B: waived as today, the suppression listed, the comment no longer warned of; the block waiver the same;
  - the three ways (the finding fixed; the comment one line away, in a clean file; a file the rule does not judge),
    and in each, removing the comment clears the finding;
  - **under pytest**: a test file with `rules_test(RULES)` over case A is run by pytest at its default options in a
    child process; the test passes and what pytest prints holds the comment's file and line, in its warnings summary;
  - a rule file whose own `.check()` runs under `eess check`: the run's report holds the finding once, in each format.

  In the kernel's tests: the same cases over a source that names its files; a named reason gives no finding.

- **Task 2 — the kernel.** `ReadFiles` and `read_files`; in `apply_filters_with` the scan of a rule with an id reads
  the findings' files and then the source's, each once, and runs for a rule with no finding left; each waiver of the
  rule's id that is not spent and not refused becomes `stale_waiver_violation` in `Filtered.stale`; `stale_said`
  keeps the refused notice alone. The same in `apply_filters_rows`. The receipt's property, its constructor and its
  merge. The emitters and the session's channel (decision 7). A refused lookup (decision 9). The test of the major
  (decision 10). Tests: a file the source does not name is not parsed; `Violation::is_error` is false for it; the
  baseline, the diff and `.excluding()` (decision 6); the round trip (decision 5).
- **Task 3 — eess-py.** `HeldWaivers::read_files`: `Named`, the project's files whose facts hold a comment. The
  words of the finding in Python's form (`# eess-exclude`). `test_a_waiver_that_waives_nothing_is_the_kernels_notice`
  is rewritten for the finding, with the reason in its docstring. Every other source answers
  `NamesNone(NotBuilt)`, except eess-mermaid's (`ReadsNoComment`) and the kernel's `DiskWaivers` (`HandedNoProject`),
  which are final.
- **Task 4 — the rows, and the decided answers.** Sabotage rows in `native/crates/eess-py-native/tests/sabotage.py`:
  "a rule with no finding reads none" (the kernel), "eess-py's source names no file" and "eess-py's source names
  only its first file", and one for each other branch that decides; each must turn a test red. The kernel's and
  eess-py's recorded cases that moved are decided, by record; the count is written under Progress.

Files: `native/crates/eess-kernel-native/src/filters.rs`, `rows.rs`, `collect_result.rs`, `terminal.rs`, `report.rs`,
`session.rs`, `cli.rs`, `words.rs`; every `WaiverSource`; `native/crates/eess-seam/src/kernel.rs` and
`packages/core/src/collect-result.ts` for the property; `native/crates/eess-py-native/src/waivers.rs`;
`packages/py/tests/test_waivers.py`; the sabotage matrix; the decided answers; changesets.

## Pull request 2 — the other dialects

Each task starts with a red test through that dialect's public door on each host it has, which also says which source
answers there.

- **Task 5 — eess-ts.** `ProjectWaivers::read_files`: the project's files whose `facts.waivers` hold an exclusion and
  that are not under `node_modules`. Tests through `eess-ts check` and through `.check()` under vitest: case A, the
  two clean files, case B, and **vitest run at its default options in a child process, whose output holds the
  comment's file and line beside a passing test**. A case with a waiver in a dependency's source: no finding. Rows:
  "names no file", "names only the first file".
- **Task 6 — eess-md.** On Node: the corpus's builders hand their documents' paths in the filter context
  (decision 3); a text corpus (`corpusFromText`) the same, looked up in its registered texts. Natively:
  `CorpusWaivers`, `TextWaivers` and `Read` answer `Named`. **The corpus keeps both the list of files that hold the
  word and each one's parse, for the corpus and not for the rule**, and the budget is measured. The mention commands'
  own copy does the same or is brought onto the kernel's ([bug 0835](../bugs/0835-eess-md-natives-mention-commands-keep-their-own-copy-of-the-waiver-filters.md) says which). Tests on Node and on the Python host:
  case A, two clean documents of which one is frozen, case B, a text corpus for A and B. Rows in
  `native/crates/eess-md-native/src/sabotage.rs` and, for the Node builder, in `check:nonvacuity`.
- **Task 7 — eess-gherkin, and the sources that name none.** eess-gherkin's builders name the feature set's files on
  each host. `NotBuilt` is deleted. A test pins each final reason: eess-mermaid `ReadsNoComment`; the kernel's
  `DiskWaivers` and a `GivenWaivers` whose request names no file, `HandedNoProject`, so eess-crossvalidate's bindings
  and a rule built by hand move nothing. Whether eess-mermaid should read a waiver at all is looked up among the
  records, and is a Draft bug if none holds it.
- **Task 8 — the decided answers of this pull request.** The notice is deleted (decision 12): the 19 case files that
  hold it, and the cases where stock said nothing and native now carries the finding. The Node host's receipt
  (`packages/core/src/collect-result.ts`, `native-seam.ts`), `reportViolations`, `finishPreset` and eess-ts's own
  terminal carry the property. The count is written into this plan.
- **Task 9 — this repository's gate can fail on it.** Every `.violations()` call of
  `scripts/check-corpus.mjs` (about eighteen) goes through one helper that reads the property before anything copies
  the array (an own property of an array is lost by a spread or a `.filter()`, which one call already does) and
  makes a non-empty one a finding of the gate, red; a call that does not go through the helper is refused by a test
  of the script's text, so the planted row below covers all of them. The
  non-vacuity row `corpus/exclusion-inert` asserts the gate's exit code where it read the notice, and one new row
  plants a waiver over nothing in a clean document and requires the gate to exit non-zero and name its line.

## Pull request 3 — this repository's own, the pages, the close

- **Task 10 — this repository's gates stay quiet.** The two waivers that waive nothing are removed
  (`work/plans/completed/0058-markdown-dialect-eess-md.md` line 349,
  `work/plans/completed/0060-full-coverage-dogfooding.md` line 230; neither file is pinned). The three accidental
  directives in records ([bug 0855](../bugs/0855-a-waiver-after-another-instruction-in-a-comment-is-dropped-in-silence.md), two on one line; [bug 0668](../bugs/fixed/0668-a-ts-file-is-masked-as-tsx-and-a-waiver-after-a-generic-arrow-is-lost.md), one) are put in code so they are not read as
  directives. Then every gate is run once and read: a finding of this kind that is left is either a third stale
  waiver or a false one, and a false one is a Draft bug with its case ([ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)'s two-runs and shared-id cases are
  measured here, on this repository). `scripts/lib/waivers-load-bearing.test.mjs` is kept: it also fails for a waiver
  of an id no gate runs, which this finding does not say. A record closed with a waiver that its move to
  `completed/` makes stale is told so by the gate from now on; the `close` skill says to remove it with the move.
- **Task 11 — the pages and the close.** `docs/violation-reporting.md`: the paragraph that ends "Directives are only
  read in files that already produced a violation, so a sanction sitting in a clean file is not reported (and costs
  nothing)" becomes: a waiver that waives nothing is a warning of the rule it names, wherever the rule's project read
  the file, an error from the next major release of the binding, on the receipt for a caller that reports for itself;
  the "Out of reach" item says the same in place of "eess prints which directive suppressed nothing".
  `docs/python.md`, beside "A comment that waives a finding still waives it": one sentence, "A comment that waives
  nothing is warned of, with its file and line (under pytest, in the warnings summary): remove it with the fix."
  That page is being corrected on `fix-eess-py-pages`; the sentence is added after that branch is merged, never
  beside it. `docs/markdown.md` where it describes the notice. The changesets.
  [Bug 0836](../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md): its second and third boxes are disposed (the third as "a warning from the first run, and still waived
  until the major: [ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)"), its first box (an id no rule holds) stays, and the record stays open for it. [ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)'s
  rows from `pending` to `gated`, each with its test. This plan to `completed/`.

## What each door shows, before and after

| Door                                        | Today, case A | After, case A                                                                             | After, case B                                 |
| ------------------------------------------- | ------------- | ----------------------------------------------------------------------------------------- | --------------------------------------------- |
| `eess check`, `eess-ts check` (terminal)    | nothing       | the finding, as a warning; `✓ … · 1 warning`; exit 0                                      | as today: waived, the suppression listed      |
| the same, `--format json`                   | nothing       | in `violations` with `severity: "warn"`; `summary.warnings` 1, `summary.errors` 0; exit 0 | as today: `commentSuppressed`                 |
| the same, `--format github`                 | nothing       | a `warning` annotation at the comment's file and line; exit 0                             | as today                                      |
| a rule file's own `.check()` under that run | nothing       | writes nothing; the run's report holds it once, in each format                            | as today                                      |
| `.check()` under vitest                     | nothing       | the warning printed with the passing test; no throw                                       | passes; nothing said of the waived finding \* |
| `.check()` under pytest, and `rules_test()` | nothing       | an `ArchWarning` in pytest's warnings summary, counted; the test passes                   | the same \*                                   |
| `.warn()`                                   | nothing       | written with the rule's warnings; no throw                                                | the same \*                                   |
| `.violations()`                             | `[]`          | `[]`, its receipt's `staleWaivers` holding the finding; nothing written                   | `[]` \*                                       |
| `reportViolations`, `finishPreset`          | nothing       | written as a warning in the caller's format; no throw; the receipt handed back holds it   | as today                                      |
| `check:corpus` here (its own report)        | nothing       | red: the gate reads the property                                                          | as today                                      |

\* That `.check()` says nothing of a finding a comment waived is [bug 0537](../bugs/0537-eess-md-alone-has-no-run-level-services.md)'s, and stays there.

## Breaking, by RELEASING.md's words

Not breaking as built: no passing build goes red. No exit code, no throw, and no element or length of a
`.violations()` array changes ([ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) clause 4, each with a test). What an adopter sees is new output where an
emitter runs: a warning in a report that had none, a `warning` annotation in a pull request, one more warning in
pytest's summary. A run whose caller fails on any output on stderr, on any annotation, or on any Python warning
(`-W error`) is changed by it; the changeset says so in those words, under no Breaking marker. The stale notice's text
on stderr goes (the finding replaces it), which a test that reads stderr for those words would see: the changeset
names it. The receipt gains a property, which a caller that compares a whole receipt with `toEqual` against an array
it built by hand would see where a stale waiver stands; named too. `@nielspeter/eess-binding`, `@nielspeter/eess` and
eess-py take a `minor`; each package whose tests or pages change is named.

## Test inventory

- `packages/py/tests/test_waivers.py`: task 1's list; a waiver with no reason over nothing in a clean file is the
  warning and not an error, and a violation then under it is today's error; under `--baseline` the finding is not
  held back and `eess baseline` writes no entry for it; under `.excluding()` it is not removed (each with its filter
  removing a real finding, read at `.violations()` and at `.check()`); a waiver over the
  comment's own line does not waive it.
- Kernel (`filters.rs`, `rows.rs`, `terminal.rs`, `collect_result.rs`, `cli.rs`): the scan reads the source's files
  once; a file not named is not parsed; `Named(vec![])` and each reason are told apart; a refused lookup of a
  source-named file adds no finding and reads no disk; a refused waiver stays refused; a rule with no id is told as
  today; the merge carries the property and drops a repeat; a receipt with the property written by each emitter in
  each format, with no throw; a terminal under a run writes nothing and the run reports once; `is_error`, the
  baseline and the diff where `finish_run` adds it; a finding with `bypassFilters` is an error after a round trip;
  the test of the major.
- Node (`packages/core/tests`): the receipt's property through `collectResult` and `mergeCollectResults`;
  `reportViolations` and `finishPreset` with it.
- eess-ts, eess-md, eess-gherkin: tasks 5 to 7's lists, on each host; eess-ts under `--changed` (the finding is kept in
  a file the diff does not name).
- The runners: pytest (task 1) and vitest (task 5), each at its default options, reading what it prints.
- Sabotage rows: the kernel's one; "names no file" and "names only the first file" for each of eess-py, eess-ts,
  eess-md and eess-gherkin.
- `check:nonvacuity`: `corpus/exclusion-inert` by exit code, and the new row.

## Out of scope

- **The error.** The first major release of `@nielspeter/eess-binding` after this ships, held by decision 10's test.
- **`.excluding()`.** [Spike 0386](../spikes/0386-strings-that-name-code.md)'s ruling.
- **A waiver of an id no rule of the run holds.** [Bug 0836](../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md)'s first box.
- **A waiver bound to the identity of what it waived.** A proposal, after [plan 0346](./0346-a-finding-is-identified-by-the-code-it-matched.md).
- **A rule whose builder names no files.** [Bug 1105](../bugs/1105-a-rule-whose-builder-names-no-files-is-not-told-of-a-waiver-that-waives-nothing.md).
- **A file only the source names whose text cannot be consulted.** Nothing is said until the major ([ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md), what it
  leaves open).
- **What `.check()` says of a waived finding.** [Bug 0537](../bugs/0537-eess-md-alone-has-no-run-level-services.md).

## Progress

- [ ] Pull request 1 — tasks 1 to 4: the kernel's scan and finding, and eess-py (handed over 2026-12-28 for review,
      not merged; see the notes below)
- [ ] Pull request 2 — tasks 5 to 9: eess-ts, eess-md, eess-gherkin, the reasons, this repository's gate
- [ ] Pull request 3 — tasks 10 and 11: this repository's own waivers, the pages, the close

## Notes

**2026-12-28, pull request 1 as handed over** (branch `warn-a-waiver-that-waives-nothing`), each line as measured:

- **Red first.** The 18 new tests of `packages/py/tests/test_waivers.py` were run on a wheel of the tree with the
  engine unchanged: 18 failed. [Bug 0836](../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md)'s reproduction had been run as written on the released eess-py 1.0.0
  ([spike 1092](../spikes/1092-what-a-waiver-left-over-a-clean-line-excuses-and-what-saying-so-costs.md)): exit 0, nothing said. It was not run again on that unchanged wheel.
- **Green.** On a wheel of the changed tree the same reproduction says the warning at line 1 of `lending/shelf.py` and exits
  0 (`0 failing · 1 warning`); with the violation written under the comment it is waived as before and the warning
  is gone. `test_waivers.py`: 36 passed.
- **Recorded answers that moved: none found**, so nothing was decided. The tests of eight crates (the kernel,
  eess-py, the seam, eess-ts, eess-md, eess-mermaid, eess-gherkin, eess-crossvalidate, their recorded cases among
  them) passed on the tree merged with `eess-py-next` at 1f35438db, in 44 minutes. After that run the kernel's filters
  were split into parts, the placeholder answers were replaced by the default of decision 1, and `eess-py-next` was
  merged in once more (49ac12b72). On that last tree the kernel's and the seam's unit tests and eess-py's unit,
  `rests`, rule-case, facts-case, `words` and `one_read_held` tests were run and pass; the other dialects' tests, the
  kernel's and the seam's other test targets and eess-py's laws were not run again on it.
- **Tests that held the notice and hold the finding now:** two of `native/crates/eess-py-native/tests/rests.rs` and
  one of `test_waivers.py`, each saying why.
- **18 sabotage rows** (`stale waivers: …`), each run and red by the test that holds it.
- **This repository's own Python rules** (`arch_rules.py`, 7 rules) say no waiver that waives nothing.
- **Python suites on a wheel of the last tree:** `packages/py` 816 passed and 2 failed, both `tests/test_package.py`'s reading of the
  installed version, which a local preview wheel does not have; `packages/core/python` 238 passed.
- **Not built here**, by decision 12: the Node host's receipt, `reportViolations`, `finishPreset`, and the deletion of
  the notice with its 19 case files.
