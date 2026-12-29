# Plan 1094: a waiver that waives nothing is an error

## Status

- **State:** Done — built 2026-12-28 and 29, both parts on one branch and in one pull request into `eess-py-next`, so that the
  error ships in every dialect at once. The decision is [ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)'s (Proposed). That the finding is an error at every door from the
  release that ships it is the owner's decision of 2026-12-28, in the owner's words as the coordinator relayed them:
  "dont we agree that a 'waiver comment' make no sense if the code chages and should be an error?" and "a 'warning'
  can and will be ignored by a ai agent". This plan was first written, and its first pull request first built, for a
  warning until a major release (the coordinator's decision under the owner's delegation); it was revised on
  2026-12-28 and the warning's machinery taken out again. Nothing of it merges before the owner has read [ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md).
- **Priority:** High — a green over a violation, excused by a comment written for another
  ([bug 0836](../../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md), regraded High on its evidence of 2026-12-28).
- **Effort:** Medium — two pull requests on one branch, about eight and about seven tasks of an hour or two.
- **Created:** 2026-12-28
- **Context:** [bug 0836](../../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md), met by the adoption of eess-py 1.0.0 in a second Python adopter's project;
  [spike 1092](../../spikes/1092-what-a-waiver-left-over-a-clean-line-excuses-and-what-saying-so-costs.md); [bug 0255](../../bugs/fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md), whose boundary this reverses;
  [bug 0837](../../bugs/fixed/0837-a-reasonless-waivers-finding-says-it-suppresses-a-real-finding-when-it-suppresses-nothing.md), which it closes.

## Problem

A waiver comment with a reason, left over a line where its rule finds nothing, in a file where that rule has no
finding, is told to nobody. When a violation of that rule later lands on the line, it is waived and the run exits 0.
Measured on eess-py 1.0.0, eess-ts 1.0.7 and eess-md 1.0.6, for the line and the block waiver; through `.check()` the
waived finding is then said by nothing ([spike 1092](../../spikes/1092-what-a-waiver-left-over-a-clean-line-excuses-and-what-saying-so-costs.md), with reproductions to paste).

The cause is where the kernel reads waivers. In `native/crates/eess-kernel-native/src/filters.rs`, as released:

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

and `read_waivers` names the files to read from the findings alone. So a rule with no finding reads no waiver, and a
rule with findings reads the waivers of their files only. The same two steps are written a second time for findings
held as columns (`native/crates/eess-kernel-native/src/rows.rs`, `apply_filters_rows`), and a third time in eess-md's
mention commands ([bug 0835](../../bugs/0835-eess-md-natives-mention-commands-keep-their-own-copy-of-the-waiver-filters.md)).

Where the rule does have a finding in the file, a waiver that waived nothing is said by a notice on stderr
("Exclusion comment for '…' at …:N suppressed nothing") and the run's verdict is what the findings make it.

## What exists (surveyed 2026-12-28)

- **The door a source answers at.** Every caller of the filters hands the kernel a `WaiverSource`. Nine
  implementations outside tests: eess-ts's `ProjectWaivers` (`native/crates/eess-ts-native/src/eval.rs`) and its
  `DiskWaivers` (`native/crates/eess-ts-native/src/reader.rs`); eess-md's `CorpusWaivers`
  (`native/crates/eess-md-native/src/builder.rs`), `TextWaivers` (`native/crates/eess-md-native/src/findings.rs`) and
  `Read` (`native/crates/eess-md-native/src/ledger_findings.rs`); eess-py's `HeldWaivers`
  (`native/crates/eess-py-native/src/waivers.rs`); the seam's `GivenWaivers`
  (`native/crates/eess-seam/src/kernel.rs`); the kernel's `DiskWaivers`, which eess-gherkin's native builder and the
  kernel's own `terminal::violations` use as it is; and eess-mermaid's `NoComments`, which reads none.
- **Which door a rule ends through.** A rule of eess-py's or eess-ts's is judged and ended by its own engine, with its
  own source, which holds the project (eess-ts parses every file's waivers as it reads the project; eess-py keeps
  every comment that names `eess-exclude` among a file's facts). A rule of eess-md's or eess-gherkin's is judged by
  its engine and **ended by the kernel's terminal through the seam, on both hosts** (`terminalRequest` in
  `packages/core/src/native-seam.ts`; `reported(...)` in `packages/core/python/src/eess/_runtime.py`), where the
  source is `GivenWaivers`: the registered text of a finding's file ([ADR-024](../../../adr/024-a-claimed-files-waivers-are-read-from-its-registered-text.md)), else the disk. Nothing there names
  the files of a project. eess-crossvalidate's bindings end in the kernel's `terminal::violations`, with the kernel's
  `DiskWaivers`.
- **The finding that is this one's model.** `undocumented_violation_in` (`filters.rs`): a configuration finding at
  the comment's file and line, `bypass_filters: true`, its remedy in the host's words, made for the rule the comment
  names and no other ([bug 0815](../../bugs/fixed/0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md)). Such a finding already leaves by every door on both hosts as
  [ADR-014](../../../adr/014-the-emitter-refuses-a-verdict-without-evidence.md) §5 says: in the array, on the throw, thrown by `.warn()`, kept by a baseline and a diff, counted as an error.
- **The word has one owner.** `parse_classified` returns at once for a text that does not hold `eess-exclude`
  (`native/crates/eess-kernel-native/src/exclusion_comments.rs`).
- **The notice.** 19 recorded case files hold "suppressed nothing" (152 times), in `native/conformance/cases`: 3 the
  kernel's, the rest eess-ts's, the gates', the host's and crossvalidate's. Outside the recorded cases, 21 mentions in
  10 test and script files, and 85 fixture lines that hold a waiver.

## The cost, measured

[Bug 0255](../../bugs/fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md) chose silence for cost, so the cost is measured before it is paid (2026-12-28, one search of each text for the
directive's word, the texts already in memory, the best of five; a search in Python, not the built scan):

| Corpus                                                            | Files | Size    | One search of every text | Files that hold the word |
| ----------------------------------------------------------------- | ----- | ------- | ------------------------ | ------------------------ |
| This repository's `work/`, `adr/` and `docs/` (the corpus gate's) | 1,057 | 12.6 MB | 9 ms                     | 92                       |
| The largest Python project of the corpus (by its count of `.py`)  | 6,564 | 70.9 MB | 51 ms                    | 0                        |

For eess-ts and eess-py no search is needed (the waivers and the comments are facts of the read). For eess-md, 92
documents here hold the word and are parsed for directives. **The budget:** `check:corpus` on this repository grows by
no more than 0.3 s for the whole run, measured before and after eess-md names its files; that holds for a run and not
for a rule only if the list of files and each file's parse are kept for the corpus.

## Decisions

Each is [ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)'s unless it says "here"; those were decided from the code and can be overruled.

1. **A source answers with a type** (clause 2):

   ```rust
   fn read_files(&mut self) -> ReadFiles;

   pub enum ReadFiles {
       Named(Vec<String>),
       NamesNone(NamesNone),
   }
   pub enum NamesNone {
       ReadsNoComment,  // eess-mermaid
       HandedNoProject, // a rule built by hand; a binding of eess-crossvalidate
       NotBuilt,        // until the last source answers
   }
   ```

   `Named(vec![])` says "my project holds no file with a directive", and is a different value from each reason. While
   a source is not built the method has a default that answers `NamesNone(NotBuilt)`; a test fails when eess-binding's
   version moves while that variant exists, so no release is cut on it; pull request 2 deletes the default with the
   variant, and from then a source that does not answer does not compile.

2. **"The files a rule read" are the files of the rule's project** (its handle, its corpus, its feature set), not
   the files its selectors chose (here). A waiver in a file the rule does not select today waives the day a selector
   widens or the file is unfrozen, and a source is built for a project, not for a rule. They are the project's own
   files, those it takes in itself (decision 12). Kept on 2026-12-28 by
   the coordinator, under the owner's delegation, against a narrower scan of the files a rule selects: a waiver in a
   file its rule does not judge is an error, since its author can remove it and it is [bug 0836](../../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md)'s own shape the day
   the file comes into reach.
3. **One finding, made once, in the kernel, and it is an error** (clauses 1 and 3). `stale_waiver_violation`, beside
   `undocumented_violation_in` and written as that one is: `bypass_filters`, the comment's file and line, the three
   ways in its message, and the family's sentence that nothing suppresses it. It goes among the rule's findings, so
   every door on every host carries it with the machinery a configuration finding already has: no property beside the
   array, no special writing, no test that holds a later date.
4. **The notice is deleted for every source** (here). Where a rule has a finding in the file, a waiver that waived
   nothing is known to be stale whoever the source is: it is this finding there too. Only what a source's files add
   (a file with no finding of the rule) waits for that source to answer.
5. **A waiver with no reason that waives nothing is one error, the stale one** (clause 4; the coordinator's decision
   of 2026-12-28 on this plan's proposal). Today's "This exclusion states no reason … it is silently suppressing a
   real finding" is false where it suppresses nothing. It closes [bug 0837](../../bugs/fixed/0837-a-reasonless-waivers-finding-says-it-suppresses-a-real-finding-when-it-suppresses-nothing.md), and is a decided answer wherever a
   recorded case holds one.
6. **A refused lookup of a source-named file adds nothing** (clause 2).
7. **The recorded cases that change are decided answers** under [ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md), [bug 0836](../../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md) and
   [bug 0837](../../bugs/fixed/0837-a-reasonless-waivers-finding-says-it-suppresses-a-real-finding-when-it-suppresses-nothing.md), each written by running native in the pull request that changes the engine; a stock answer is never
   edited (`native/conformance/SCHEMA.md`). **Every replay is run and what moves is counted before one answer is
   decided.** A moved verdict that is not "a waiver that waived nothing" stops the work.
8. **A fixture that is stale on purpose stays stale, and its test expects the error; one that is stale by accident is
   mended** (the coordinator's decision of 2026-12-28). The count of each is written under Progress.
9. **This repository's gates are green at every commit CI sees** (here): a waiver of this repository's that waives
   nothing is removed in the pull request that makes its rule say so. The two in done plans were to go with pull
   request 2 (eess-md names its files) and go in this one (the coordinator's decision of 2026-12-28); neither file is
   one of the pinned records of `scripts/lib/record-mention.mjs`. The three accidental directives in records name ids no rule holds, so they are
   not this finding ([ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) clause 5) and are left as they are.
10. **The version is the owner's to say** ([ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)'s list for the owner, item 1): a `major`, or a wider rule in
    RELEASING.md. The changeset is a `major` with the marker, and names the kernel's dependents. It was a `minor` until
    2026-12-29, on the reading that a run with a comment left over was wrongly green; the enforcement review showed that
    it was right about the code, for it is green again when the comment alone is deleted.
11. **Two rules that share one id** ([ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) clause 7; the coordinator's decision of 2026-12-28 under the owner's
    delegation). Each rule makes its finding; the end of a run drops one whose comment a rule of that id spent, by the
    family's fold (the per-rule finding settled at run level, as `dedupe_config_findings` does): a suppression
    carries the waivers that made it from a rule's filters to the run, on both hosts. The ends that fold: a command's
    `check`, `baseline` and `check --fix`, `checkAll`, a preset's (which is the door a gate script has); and
    `collectViolations`, which ends no run and hands several rules' findings on. A rule alone
    says the error, whose remedy names the way out. This repository's two shared ids need nothing: `arch.rules.ts`'s
    is judged by `eess-ts check`, `scripts/check-corpus.mjs`'s by `finishPreset`, and no waiver of either is in the tree but a test's.
    One preset of the family runs two rules of one id, eess-crossvalidate's `embeddedDiagramsMatchCode`, and its end folds
    them; stock gave the finding for a comment with no reason once by each, and it is given once now.
12. **"The project's own files" are those the project itself takes in** (clause 2; the coordinator's decision of
    2026-12-29, on the review's second round). For eess-ts the files its `tsconfig.json` takes in with `files` and
    `include`; for eess-py the Python files under the root that `project()` does not leave out; for eess-md the corpus's
    documents. A file that only an import brought in is read for waivers where the rule has a finding in it, as before.
    The first round's line, a folder with a `package.json`, was wrong both ways: a package of rules whose tsconfig
    includes the others was silent over a waiver left over, and packages under one manifest were red for each other's.
13. **A rule that did not judge says nothing of its waivers** (clause 1; the coordinator's decision of 2026-12-29, on the
    review's finding that a misspelt glob told the author to delete waivers in use). In the rule: none where its findings
    hold a configuration finding, but for those the filters make of a waiver. At a run's end: none for an id of which a
    finding of the run says a rule did not judge, and none at all beside a rule file that did not load or an emitter's
    finding, which name no id. It is read off the findings themselves, which each host already hands the run, so nothing
    new crosses between a rule and its run.

## Pull request 1 — the error wherever it is already knowable

- **Task 1 — red first.** [Bug 0836](../../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md)'s reproduction as written, which must exit 1 and name the comment. In
  `packages/py/tests/test_waivers.py`: case A is a finding of the rule (`.violations()`), `.check()` and `.warn()`
  raise, `eess check` exits 1 in three formats; two clean files and one the rule's selectors do not choose; case B
  (the comment waives, and is no finding); the block; the three ways, with the comment removed; a waiver with no
  reason; an exclusion and a baseline that are present; **pytest in a child process: the rule's test fails and names
  the comment's file and line.**
- **Task 2 — the kernel.** The scan (`read_files`, `named_files`, `stale_elsewhere`); `stale_said` makes the findings
  and keeps the refused notice alone; the findings join the rule's (`apply_filters_with`, `apply_filters_rows`); one
  error for a reasonless stale waiver (`with_reason_or_spent`).
- **Task 3 — eess-py and eess-ts name their files.** `HeldWaivers::read_files`; `ProjectWaivers::read_files`, not a
  dependency's.
- **Task 4 — every replay, counted.** The table of what moves, by dialect, before any answer is decided.
- **Task 5 — the decided answers**, by record.
- **Task 6 — the fixtures and the tests that read the notice**, by decision 8.
- **Task 7 — the sabotage rows.**
- **Task 8 — two rules of one id** (decision 11): the fold at each end of a run, the sentence a rule alone says.
- **Task 9 — the records**: [ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) and this plan revised; the changeset; [bug 0837](../../bugs/fixed/0837-a-reasonless-waivers-finding-says-it-suppresses-a-real-finding-when-it-suppresses-nothing.md) closed.

## Pull request 2 — eess-md and eess-gherkin in clean files, the pages, the close

Its one open design is written below before it is built, and read first.

- eess-md's and eess-gherkin's files reach the seam's terminal on both hosts; a text corpus too; the budget measured.
- Their decided answers.
- The non-vacuity rows that plant a waiver of a rule which takes none (`gateRecordMentionWaiver` in
  `scripts/check-nonvacuity.mjs`, three forms) hold it in a file with no finding of that rule, and list the gate's
  findings exactly: they gain this one when eess-md names its files.
- Every gate of this repository run once and read, now that its two waivers that waived nothing are gone (pull request
  1): a finding of this kind that is left is a third stale waiver or a false one, and a false one is a Draft bug with
  its case (the two-runs case of [ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) is measured here).
- The default of `read_files` and `NotBuilt` deleted; a test pins each final reason (eess-mermaid's, the kernel's
  own).
- The pages: `docs/violation-reporting.md` (the paragraph that ends "a sanction sitting in a clean file is not
  reported (and costs nothing)", and the "Out of reach" item), `docs/python.md` beside "A comment that waives a
  finding still waives it", `docs/markdown.md` where it describes the notice: a waiver left over a mended line is an
  error; remove it with the fix.
- [Bug 0836](../../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md): its second and third boxes done, its first (an id no rule holds) stays open. [ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)'s rows from
  `pending` to `gated`. This plan to `completed/`.

## Pull request 2's open design: how eess-md's and eess-gherkin's files reach the seam's terminal

Written 2026-12-28 before any of it is built, to be read first. Read from the code; nothing here was run.

**The door.** A rule of eess-md's is judged by its engine, which answers a receipt and the rule as the kernel reads
it, and is then ended by the kernel's terminal through the seam. On the Python host `reported()`
(`packages/core/python/src/eess/_engine.py`) sends the engine's answer on as it came: "whose receipt and whose rule go
on as they came: read by one reader, the rule cannot lose an exclusion between two". On the Node host
`terminalRequest` (`packages/core/src/native-seam.ts`) sends the receipt, the rule as the TypeScript builder holds it
(`ruleData(ctx)`), and the realm's registry of texts. In the seam the source is `GivenWaivers`
(`native/crates/eess-seam/src/kernel.rs`): the registered text of a file a finding names
([ADR-024](../../../adr/024-a-claimed-files-waivers-are-read-from-its-registered-text.md)), else the disk.

**Who knows the corpus's files today.** The engine: eess-md's native corpus holds every document and its text, and
its own source (`CorpusWaivers`, `native/crates/eess-md-native/src/builder.rs`) answers a file's waivers from it. On
Node the corpus also registers its texts by root (`registerSourceText`, `packages/md/src/corpus.ts`), so the registry
knows every claimed file, but not which rule runs over which root. The host's builders know their corpus too, in two
languages.

**Way 1: each host's builder says its files.** The TypeScript and the Python builder each put the corpus's paths in
what they hand the terminal. Two implementations of one fact, in generated and hand-written host code, for each
dialect that has a project; a third host ([ADR-027](../../../adr/027-every-host-language-writes-every-dialect.md)'s others) writes it again. A builder that forgets is the hole of
[bug 1105](../../bugs/1105-a-rule-whose-builder-names-no-files-is-not-told-of-a-waiver-that-waives-nothing.md).

**Way 2: the engine's answer names the files, and each host relays it.** The engine that judged the rule says, in the
rule it already answers for the kernel (`RuleContext::said()`, which the seam reads back with `context_of`: "every
member that is read there, so that none is lost between two engines"), which files of its corpus hold a directive.
`GivenWaivers` answers `Named` with them, and `HandedNoProject` where the rule names none. On the Python host nothing
is written: the rule goes on as it came. On the Node host the rule is the builder's own object, so one relay is
needed there: the engine's answer for a builder of a registered dialect (`receiptOf` in `native-seam.ts`) hands the
list to the terminal request of the same builder.

**A third way, ruled out:** let `GivenWaivers` name every file the registry claims. It needs no host and no engine
code, but it reads every registered root for a rule that runs over one, and a waiver of that rule's id in another
corpus would be an error it does not deserve; and the Python host has no registry of that kind.

**Choice: way 2.** It is the family's mechanism for this (the engine materialises the fact, as
[ADR-013](../../../adr/013-the-kernel-takes-the-fact-not-the-project.md) has it, and the rule's context is the one thing both engines already read); it is written once
for each dialect, in Rust, where the corpus is; and the list is the engine's own, so it cannot disagree with what the
rule was judged over. Its cost is the one relay on Node, and that the kernel's row filters (`apply_filters_rows`,
which a receipt handed as columns goes through) must ask the source as `apply_filters_with` does.

**As built, 2026-12-29:** way 2, and three things this note had otherwise.

- **The Python host is not free of it.** `reported()` names each finding's file as the rule's author does and sends the
  registered texts of the files the findings name; the list goes the same two ways, in one place.
- **The rows' filters** (`apply_filters_rows`) ask the source, as foreseen: a host may hand a receipt's findings as columns.
- **eess-gherkin has no file to name.** The kernel reads no comment of a `.feature` file ([bug 0421](../../bugs/0421-a-waiver-in-a-file-the-kernel-cannot-lex-is-ignored-in-silence.md)), so no file of a
  feature set can hold a waiver. Its engine is unchanged, and a test there fails the day the kernel reads one.

A rule is handed the documents that hold a waiver of its own id and no other (`WaiverIndex`), read once for a corpus, so
the terminal reads as many files as the rule has waivers in. The gate commands of eess-md-native's own binary, which no
host calls, answer by a third reason, that they replay a gate as it was recorded.

**To be confirmed by the first red test of each host, before anything is built on it:** that eess-md's `.check()` on
Node and on Python both end in `GivenWaivers` (read, not run); what `receiptOf` holds of the engine's answer on Node
when the terminal is asked; and that eess-gherkin's builders go the same way on both hosts.

## Breaking, by RELEASING.md's words

A passing build that holds a waiver that waives nothing goes red. RELEASING.md's exception, "A fix that makes a wrongly
green run red is not a break", does not cover it: the run was right about the code, and what was wrong was the comment. So by that rule as it
stands it is a break, and a break is a `major` (decision 10). [ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) lists each run that was right and turns red.

## Out of scope

- **`.excluding()`.** [Spike 0386](../../spikes/0386-strings-that-name-code.md)'s ruling.
- **A waiver of an id no rule of the run holds.** [Bug 0836](../../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md)'s first box.
- **A waiver bound to the identity of what it waived.** A proposal, after [plan 0346](../0346-a-finding-is-identified-by-the-code-it-matched.md).
- **A rule whose builder names no files.** [Bug 1105](../../bugs/1105-a-rule-whose-builder-names-no-files-is-not-told-of-a-waiver-that-waives-nothing.md).
- **eess-md's mention commands' own copy of the filters**, which still says the notice: [bug 0835](../../bugs/0835-eess-md-natives-mention-commands-keep-their-own-copy-of-the-waiver-filters.md). No host, gate or
  adopter reaches those two commands, so nothing this plan claims rests on them.
- **What `.check()` says of a waived finding.** [Bug 0537](../../bugs/0537-eess-md-alone-has-no-run-level-services.md).

## Progress

- [x] Pull request 1 — the error wherever it is already knowable (built 2026-12-28 and 29; it merges, with part 2, when [ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)
      is Accepted)
- [x] Pull request 2 — eess-md in clean documents, eess-gherkin's answer, the pages, the close (built 2026-12-29 on the same
      branch; "As built" above)

Deferred: none

## Notes

**2026-12-29, what moved** (task 4's table, decision 7), every replay of the engines run:

| Answers                                                          | Moved | Pinned before under                                                                                                                                                                                                                                     | Why                                                                                                                                                                               |
| ---------------------------------------------------------------- | ----- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| eess-ts's command lines (`eess-ts-cli`, `-commands`)             | 65    | [bug 0815](../../bugs/fixed/0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md) 58, finding 6086 6, [bug 1088](../../bugs/fixed/1088-the-summary-counts-a-rule-whose-findings-the-baseline-holds-back-as-failing.md) 1 | two waivers of the fixture that waive nothing, 59; three of eess's own sources at stock's commit, 6                                                                               |
| eess-ts's rule cases (`eess-ts`)                                 | 16    | finding 6086 8, none 8                                                                                                                                                                                                                                  | a fixture shared by rules of one id, or a waiver finding 6086 had already put out of reach, 13; one out of reach on purpose, 1; one on the second of a duplicate pair, 2          |
| The gates (`gates`)                                              | 8     | none                                                                                                                                                                                                                                                    | each case plants the comment                                                                                                                                                      |
| The kernel's pool and `applyFilters`                             | 7     | none                                                                                                                                                                                                                                                    | stock's own scenarios of the notice; two of them [bug 0837](../../bugs/fixed/0837-a-reasonless-waivers-finding-says-it-suppresses-a-real-finding-when-it-suppresses-nothing.md)'s |
| eess-md's rule cases (`eess-md`)                                 | 2     | none                                                                                                                                                                                                                                                    | an unused waiver, on disk and as a text                                                                                                                                           |
| eess-crossvalidate's bindings (`crossval`)                       | 1     | finding 6075                                                                                                                                                                                                                                            | its stale-waiver document, and the preset of two rules of one id (decision 11)                                                                                                    |
| eess-md through its Node host (`host`)                           | 9     | none                                                                                                                                                                                                                                                    | a finding whose line or file is the caller's own object; in six only the notice is gone, for writing the file throws as in stock                                                  |
| The same rule cases as an adopter's rule files (`ts-rule-files`) | 6     | finding 6086 5, none 1                                                                                                                                                                                                                                  | the shared fixture again, through the built `eess-ts check`                                                                                                                       |

114 in all, each decided under [bug 0836](../../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md). Each was read, and then proven by a script over every one of them: the new
findings taken out of the new answer, with the counts, the numbering and the exit code that follow from them put
back, what is left equals the answer pinned or recorded before. For the bindings, kept as hashes, each of the 725
variants gives stock's own hash again. The first count of this plan's build was 95 and
wrong: three runners stop at the unlisted cases before they name a changed pin
([bug 1135](../../bugs/1135-a-replay-that-stops-at-an-unlisted-case-names-no-pinned-answer-that-changed.md)).

**2026-12-29, after the enforcement review** (decisions 12 and 13, and what it found beside them): `baseline` lists these
comments apart, each with its line and what to do; `collectViolations` (the kernel's and eess-ts's) folds as a run does;
what `dispatchRule` writes of a warning rule leaves the comment to the preset's end; the message names a fourth way, an
`.excluding()` that takes the finding first; [bug 1105](../../bugs/1105-a-rule-whose-builder-names-no-files-is-not-told-of-a-waiver-that-waives-nothing.md)'s scope measured and corrected.

**2026-12-29, after its second round:** decision 12 drawn anew, by what the tsconfig takes in; a project taken in hand (a
ts-morph project the caller holds) tells what an import brought in from what the caller made; the version a `major`; the
owner's list holds every run that was right and turns red, each with its way out, the two interpreters measured. And of
its own finding, in the same words: a comment that names several rules is no longer said to be removed whole, for it may
be in use for the others.

**2026-12-29, the sabotage rows** (task 7): 26 rows named "stale waivers: …", each run red once against the tests its file
is routed to. Two survived first and mended their test: the end of a run folds what a rule's own gate cannot, a waiver
spent after the first rule was judged, and the test had spent it before.

**2026-12-28, what the fold missed when first built:** the `baseline` command on both hosts, `check --fix`, and eess-md's
`adrEnforcement`, which told its host nothing of what its waivers had removed. Each has a test through its public door.

**2026-12-28, the first build, for a warning.** Pull request 1 was built for the earlier decision (a warning on the
receipt until a major release) and reviewed as doing what it said for eess-py. With the owner's decision the same day
its machinery was taken out again on the same branch: the receipt's property, the session's channel, the terminals'
special writing, the run's two lines, the Python host's `Receipt.stale_waivers`, the check that held the major. What
it measured stands: the 18 red-first tests, the pytest child process, the rows for the scan.
