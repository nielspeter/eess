# [Spike 1092](./1092-what-a-waiver-left-over-a-clean-line-excuses-and-what-saying-so-costs.md): what a waiver left over a clean line excuses, and what saying so costs

Run 2026-12-28, time-boxed to three hours (it used under one), on `spike-left-over-waiver`, cut from
`eess-py-adoption-records` at 66b95e6ef. No product code: it brings a design back for a decision. The question is
[bug 0836](../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md)'s, as regraded on its evidence of 2026-12-28: a waiver with a reason, left over a line its rule finds nothing
on, is told to nobody, and excuses the next violation of that rule that lands there. Where does that hold, why does
the stale notice not fire, how much of it exists, and what are the designs.

**Answer: it holds in every dialect run (eess-py 1.0.0, eess-ts 1.0.7, eess-md 1.0.6), for the line and the block
waiver alike, and it is a recorded decision whose consequence was not weighed.** The kernel reads a file's waivers
only where the rule being filtered has a finding in that file
([bug 0255](../bugs/fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md) pinned this, for cost). So a waiver in a file with no finding of its rule is never read, and
the day a violation lands under it, it is read for the first time, and waives. Through `.check()` (eess-md's only door,
and eess-ts's in a test) the waived finding is then said by nothing at all; the command lines list it. The builder's
`.excluding()` does not share the gap: a pattern that matches nothing is noted in every run. This repository holds 26
waivers its gates judge, of which 2 waive nothing today, both told to nobody; the 314 Python projects of the corpus
hold none. **Recommended: the rule reads its waivers in every file it read, and one that waives nothing is a finding
(what [ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) drafted), in about eleven tasks.** It turns a green run red where a stale waiver stands, which is a breaking
change and the owner's to accept; said as a warning first, it breaks nothing and can ship in a minor release.

## What the records decide, and what they do not

- **[ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) binds nothing.** Its Status reads "not ready to rule", and "Nothing below binds". Its rule 1 ("an exclusion is
  resolved against the rule's own violations. One that matches none is a configuration finding") speaks of exclusions as
  one thing. Its review ([spike 0386](./0386-strings-that-name-code.md), "Review") objected to the stale half for `.excluding()`: `silent()` and a
  list of patterns shared by several rules would have no remedy. That objection is about patterns in a rule file. No
  record objects to it for a waiver comment, which names one rule, in one file, at one line.
- **Where waivers are read is decided, and recorded.** [Bug 0255](../bugs/fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md)'s fix: "Directives are only read in files that already
  produced a violation — the gate that keeps this cheap. So a sanction in a clean file is never seen", and its
  verification asks that the report not fire on "`eess-exclude-start`/`-end` regions covering a violation-free span",
  which "holds by construction". `docs/violation-reporting.md` says the same to adopters ("a sanction sitting in a
  clean file is not reported (and costs nothing)"). The reason given for a notice and not a finding is "The violation the
  directive failed to cover is already firing, so the build is red and the author is looking at it". That reasoning
  covers a waiver that misses its line. It does not cover one whose finding was fixed: there the build is green, nobody
  is looking, and no record weighs what the comment does next.
- **Who reads a waiver.** The kernel's one parser ([ADR-012](../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md)), from the file's registered text or the disk
  ([ADR-024](../../adr/024-a-claimed-files-waivers-are-read-from-its-registered-text.md) clause 8: "The registry's one reader is the waiver scan in the kernel's `applyFilters`"). The kernel has
  no project ([ADR-013](../../adr/013-the-kernel-takes-the-fact-not-the-project.md)): it knows the files its findings name and no others.
- **This repository already checks it by hand.** [Bug 0177](../bugs/0177-the-load-bearing-waiver-check-covers-one-rule-of-four.md): "A waiver can name a live rule, sit in a file that
  legitimately holds waivers … and cover nothing at all", three times on one branch.
  `scripts/lib/waivers-load-bearing.test.mjs` runs every rule a waiver in `packages/*/src` names and compares counts,
  because "Only the run's suppression list can tell a load-bearing waiver from a dead one". An adopter has no such test.
- **A waived finding is not said through `.check()` in eess-md** ([bug 0537](../bugs/0537-eess-md-alone-has-no-run-level-services.md): "is not told what an in-file waiver
  suppressed"). Measured here for eess-ts's `.check()` too.

## Method

- **Released packages, from their registries**, in a scratch folder: eess-py 1.0.0 (with eess 1.0.6 and eess-binding
  1.1.0, PyPI, CPython 3.13), `@nielspeter/eess-ts` 1.0.7 and `@nielspeter/eess-md` 1.0.6 (npm, Node 24.22.0). One
  invented project for each: a Python package with a rule that forbids reading `os.environ` and `os.getenv`; a
  TypeScript project with a rule that forbids a call of `eval`; two Markdown documents under a rule that internal links
  resolve. eess-py and eess-ts through their command lines (`eess check`, `eess-ts check`, `--format terminal`), eess-md
  through `.check()` in a script, which is the only door it has; eess-ts's `.check()` once, for case B. Everything run
  is under "The reproductions" below.
- **Two cases for each form.** A: the waiver stands over a line the rule finds nothing on, in a file where the rule has
  no finding. B: a violation of the rule is then written on that line. Two controls: A2, the same waiver in a file where
  the rule has a finding on another line; A3, the rule has a finding in another file only.
- **The forms**: the line waiver, the block waiver (`eess-exclude-start` to `eess-exclude-end`), each with a reason and
  the line waiver without one, and the builder's `.excluding()` with a pattern. There is no file-level form: the parser
  has six patterns, the line, the start and the end, each as a code comment and as an HTML comment
  (`native/crates/eess-kernel-native/src/exclusion_comments.rs:112`).
- **The count** in this repository: every tracked `.ts`, `.mts`, `.mjs`, `.js`, `.md`, `.mmd` and `.feature` file that
  holds the text `eess-exclude` (175 files hold it; most are recorded cases and tests that write it in strings), read by
  the kernel's own `parseExclusionComments` from the built tree, one entry for each rule id a directive names. Which of
  them waive something: for `packages/*/src`, the repository's own test above; for the Markdown ones, the corpus gate
  run once with the five directives' word changed so they are not read (line counts kept), then the files restored. The
  dogfood gates run once each, read for `Unused exclusion`.
- **The Python corpus** (314 projects, 1.3 GB, read only): searched for the text `eess-exclude`.
- eess-mermaid, eess-gherkin and eess-crossvalidate were read, not run: each calls the kernel's same `apply_filters`.

## Measured: where it holds

| Released dialect | Form                           | A: a waiver over nothing, the rule has no finding in its file | B: a violation then lands there                                                                                                              |
| ---------------- | ------------------------------ | ------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| eess-py 1.0.0    | line waiver, with a reason     | nothing said, exit 0                                          | **waived, exit 0**; listed: "1 finding suppressed by inline # eess-exclude comments", with file and line                                     |
| eess-py 1.0.0    | block waiver, with a reason    | nothing said, exit 0                                          | **waived, exit 0**; listed the same way                                                                                                      |
| eess-py 1.0.0    | `.excluding(pattern(…))`       | said: `Unused exclusion … matched zero violations`, exit 0    | excluded. The rule's only finding: red ("suppressed every one of them"). Beside another finding, or under `.expect_all_excluded()`: not said |
| eess-ts 1.0.7    | line waiver, with a reason     | nothing said, exit 0                                          | **waived, exit 0**; `eess-ts check` lists the file (no line), in the terminal, github and JSON formats; `.check()` says nothing              |
| eess-ts 1.0.7    | block waiver, with a reason    | nothing said, exit 0                                          | **waived, exit 0**; listed the same way                                                                                                      |
| eess-ts 1.0.7    | line waiver, no reason         | nothing said, exit 0                                          | red: "This exclusion states no reason"                                                                                                       |
| eess-ts 1.0.7    | `.excluding(/…/)`              | said: `Unused exclusion`, exit 0                              | as eess-py's row                                                                                                                             |
| eess-md 1.0.6    | line waiver (an HTML comment)  | nothing said, passes                                          | **waived, passes, and nothing at all is said** (`.check()` is its only door)                                                                 |
| eess-md 1.0.6    | block waiver (an HTML comment) | nothing said, passes                                          | **waived, passes, nothing said**                                                                                                             |
| eess-md 1.0.6    | line waiver, no reason         | nothing said, passes                                          | red: "This exclusion states no reason"                                                                                                       |
| eess-md 1.0.6    | `.excluding(/…/)`              | said: `Unused exclusion`, passes                              | as eess-py's row                                                                                                                             |

The controls, the same in all three: in A2 (the rule has a finding on another line of the file) the stale notice is
written, "Exclusion comment for '…' at …:N suppressed nothing", and the run is red on the other finding. In A3 (the rule
has a finding in another file only) nothing is said of the waiver, and the run is red on that finding.

So [ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md)'s sentence is half true of what ships. `.excluding()` is resolved against the rule's findings in every run,
and one that matches nothing is said (a notice, not a finding). A waiver comment is resolved against them only in a
file that has one.

Two more things the table shows, each already a record's and neither this spike's to fix. A finding `.excluding()`
removes beside another finding is said by nothing, in any door: that is the pattern's known width
([bug 0298](../bugs/0298-an-exclusion-that-absorbs-several-subjects-says-nothing.md), and [spike 0386](./0386-strings-that-name-code.md)'s open ruling). And a baseline does not change any row: eess-py's `eess baseline` wrote no
entry for a waived finding, and `eess check --baseline` over the stale waiver said nothing of it.

## Measured: why the notice does not fire

In `native/crates/eess-kernel-native/src/filters.rs`, in the order `apply_filters_with` runs:

1. `.excluding()` is tested first, whatever the rule found (`native/crates/eess-kernel-native/src/filters.rs:337`), and
   each pattern that matched nothing is said there (`native/crates/eess-kernel-native/src/filters.rs:622`). That is why
   the builder's form speaks in a clean run.
2. **A rule with no finding left returns here, before any waiver is read**
   (`native/crates/eess-kernel-native/src/filters.rs:345`).
3. Otherwise the waivers are read from the files the findings name, each once, and from no other file
   (`native/crates/eess-kernel-native/src/filters.rs:746`).
4. The stale notice is said of each waiver that names this rule and waived nothing
   (`native/crates/eess-kernel-native/src/filters.rs:1118`), among the waivers step 3 read.

So the exact condition for silence: the rule the waiver names has no finding, after its exclusions, in the waiver's
file. Then the comment is not parsed in that rule's run, and no other rule speaks of it ("Scoped to this rule's id on
purpose", the stock kernel's comment, which the native kernel replays). It is stock's behaviour (eess 8595143, the
kernel's `execute-rule.ts`: `if (result.length > 0)` around the whole scan), carried over exactly as the oracle requires.

**Decision or accident: a decision, for cost, whose consequence nobody recorded.**
[Bug 0255](../bugs/fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md) chose it and pinned it with a test ("What the records decide" above). Searched for a record that weighs a
left-over waiver excusing a later violation: bugs, plans, proposals, spikes and ADRs holding "stale", "suppressed
nothing" or "dead waiver" (25 documents). [Bug 0177](../bugs/0177-the-load-bearing-waiver-check-covers-one-rule-of-four.md) records three dead waivers on one branch, and the test that
guards this repository's own calls one "dead weight that lies about the code" (`scripts/lib/waivers-load-bearing.test.mjs:14`); [ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) drafted the finding;
[bug 0836](../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md) is the first to measure the later violation. None decided that it may pass.

## Measured: how much of it exists

| Where                                                           | Waivers | Waive nothing today | How counted                                                                                                                              |
| --------------------------------------------------------------- | ------- | ------------------- | ---------------------------------------------------------------------------------------------------------------------------------------- |
| `packages/*/src` (TypeScript; 12 files, 5 rule ids)             | 21      | 0                   | `scripts/lib/waivers-load-bearing.test.mjs`: 21 waivers, 21 findings suppressed, by count for each file and id                           |
| `docs/`, `work/` (Markdown, all of `corpus/pointers-resolve`)   | 5       | **2**               | the corpus gate with the five not read: findings appear under three of them (4 pointers); under two, none                                |
| Directives in records that name no rule of any gate             | 3       | 3                   | parsed by the kernel as waivers with no reason: prose that quotes a directive                                                            |
| `.excluding()` in the dogfood rule files (6 calls in two files) | 6 calls | 0                   | `check:arch` (38 rules), `check:spec`, `check:family`, `check:diagram`, `check:baseline`, `check:crossval`: no `Unused exclusion` notice |
| Test fixtures (four folders)                                    | 10      | not judged          | written to be waivers, some stale on purpose; no gate of this repository reads them as its own                                           |
| The 314 Python projects of the corpus                           | 0       | 0                   | no file holds the text `eess-exclude` (1.4 s for the 1.3 GB): none of them uses eess                                                     |

The five Markdown waivers, each a directive of `corpus/pointers-resolve` outside a code fence, and what the gate found
under each once it was not read:

| Waiver                                                      | Form  | Findings under it with the waiver not read |
| ----------------------------------------------------------- | ----- | ------------------------------------------ |
| `docs/markdown.md:1085`                                     | block | 1: a broken pointer at line 1087           |
| `work/fold-audit-2026-08-19.md:291`                         | block | 2: ambiguous pointers at lines 296 and 297 |
| `work/fold-audit-2026-08-19.md:324`                         | block | 1: an ambiguous pointer at line 328        |
| `work/plans/completed/0058-markdown-dialect-eess-md.md:349` | line  | **none**                                   |
| `work/plans/completed/0060-full-coverage-dogfooding.md:230` | block | **none**                                   |

So: **26 waivers that this repository's gates judge, 2 of them stale (8%), and nothing says so.** The two are the last
two rows: each waives pointers in a plan that has since moved to `completed/`, a frozen folder where the rule judges
no pointer. They are a third way to go stale, beside "the finding was fixed" and "the line moved": the rule stopped
reading the file. The TypeScript side is clean only because [bug 0177](../bugs/0177-the-load-bearing-waiver-check-covers-one-rule-of-four.md)'s test found two dead waivers at the native cutover and
they were removed; the Markdown side has no such test and has two.

The three directives in records are [bug 0836](../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md)'s first form (an id no rule in the run holds): two on one line of
[bug 0855](../bugs/0855-a-waiver-after-another-instruction-in-a-comment-is-dropped-in-silence.md) and one in [bug 0668](../bugs/fixed/0668-a-ts-file-is-masked-as-tsx-and-a-waiver-after-a-generic-arrow-is-lost.md). They have no reason, so they can waive nothing.

Adopters' counts are not known: the corpus is of projects that do not use eess. This repository's rate is from people
who wrote eess and already guard half of it.

## The designs

What each must close is one sequence: at T1 a waiver's finding goes away and the comment stays; at T2 another violation
of that rule lands under it and is waived.

**(a) A waiver that waives nothing is a finding, in every run of its rule that read its file.**

- _What it is._ The rule reads the waivers of its own id in every file it read, not only in those its findings name,
  and each one that waived nothing is a finding at the comment's file and line: unsuppressable, as the finding for a
  waiver with no reason is, with the remedy "remove it, or write it above the line it is to waive".
- _Kernel or dialect._ Both, a little of each. The kernel owns the scan, the test and the finding, once. It cannot know
  which files a rule read ([ADR-013](../../adr/013-the-kernel-takes-the-fact-not-the-project.md)), so each dialect hands it that fact beside the findings: nine places outside
  the kernel's own terminal filter findings today (eess-ts one, eess-md three and its mention commands' own copy,
  [bug 0835](../bugs/0835-eess-md-natives-mention-commands-keep-their-own-copy-of-the-waiver-filters.md); eess-mermaid, eess-gherkin, eess-py and the seam's host rules one each). A file
  whose text does not hold the directive's word is not parsed, so the cost is one search of texts already read.
- _What it reds on the day it ships._ In this repository, 2 waivers, both Markdown, each mended by deleting one comment.
  For an adopter: every waiver whose finding was fixed, whose line moved in a file that is now clean, or whose file the
  rule no longer judges. The count is unknown outside this repository.
- _Breaking?_ Yes. RELEASING.md names "ones where a passing build simply goes red" as the group that "actually surprises
  people", and from 1.0 "every breaking change is a major version": of the kernel, and of each dialect named with it.
- _The ADR._ [ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) cannot be accepted as it is: its Status says "not ready to rule", for "review found the decision below over-claims and
  contradicts" [ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md) "and the kernel's position logic", and that it "is rewritten after the maintainer decides how
  exclusions should work". This
  needs the comment half of its rule 1 as a decision of its own: a short ADR extending [ADR-009](../../adr/009-agent-first-failure-surfaces.md) and
  [ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md), which leaves `.excluding()` to [spike 0386](./0386-strings-that-name-code.md)'s ruling, and which says that a rule reads its waivers
  wherever it read (amending what [bug 0255](../bugs/fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md) pinned and `docs/violation-reporting.md` promises).
- _Shown red._ A recorded rule case for each dialect: case A must be a finding (red today: nothing is said). One
  sabotage row in the kernel: put back the return for a rule with no finding, and case A goes green. One row for each
  dialect: hand the kernel no files, and that dialect's case A goes green. Stock says nothing in these cases, so each is
  a decided answer with the record that decided it; recorded case 169 of the corpus gate
  ([bug 0836](../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md)) is one that changes.
- _A baseline, and `--changed`._ Read from the kernel: waivers are applied inside each rule, before the run's baseline
  and before its diff filter (`native/crates/eess-kernel-native/src/cli.rs:230`). So neither changes which waivers are
  spent: a finding the baseline would hold back still spends its waiver. A finding that bypasses the filters is kept by
  both (`native/crates/eess-kernel-native/src/baseline.rs:728`, `native/crates/eess-kernel-native/src/diff_aware.rs:30`),
  so the new finding cannot be put in a baseline, and a `--changed` run reports it in a file the change did not touch.
  Both are right for a finding about the gate's own configuration, and both mean an adopter cannot defer it.
- _What it leaves open._ (1) A fix and a new violation on the same line in one change: the waiver is never stale at a
  run, and carries over. (2) One rule id judged by two runs that differ (two projects, two interpreters): a waiver that
  one run needs is stale in the other, and an unsuppressable finding gives that no remedy. That is the shape of the
  review's objection to `.excluding()`, and it was reasoned here, not measured. (3) A waiver of an id no rule in the run
  holds, mistyped or removed, is still no rule's to say: [bug 0836](../bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md)'s first form, which needs the run and not the
  rule.

**(b) A waiver binds to what it waived when it was written.**

- _What it is._ The comment carries the identity of its finding, as a baseline entry carries `subject` since
  [plan 1063](../plans/completed/1063-a-baseline-for-rules-written-in-python.md), and waives only a finding of that identity.
- _What it costs._ A new part of the directive's syntax in every dialect, which a person cannot write by hand (a hash),
  so a command that writes waivers; or a text to match (the element), which is `.excluding()` again, in a comment. Every
  waiver written until now has no identity: either they keep waiving anything (and the gap stays for all of them), or
  they all go red (a larger break than (a)'s).
- _What it rests on._ A finding's identity being trustworthy. It is not yet:
  [bug 0159](../bugs/0159-violation-identities-collide-across-distinct-findings.md) and [bug 0338](../bugs/0338-a-match-with-no-enclosing-declaration-has-a-positional-identity.md) are open, and [plan 0346](../plans/0346-a-finding-is-identified-by-the-code-it-matched.md) and its children are not built.
- _What it leaves open._ A second violation of the same identity (the same name read again on that line) is covered,
  as in a baseline. Stale waivers stay, told to nobody, each still reading as "there is an exception here".
- _The ADR._ A new one, after the identity's own ([plan 0534](../plans/0534-the-adr-a-finding-is-identified-by-the-code-it-matched.md)). It is the only design that closes (a)'s gap 1.

**(c) Both.** (a) first, for it stands alone. (b) is then a feature to ask for by a proposal once identity is settled,
with (a)'s gap 1 as its measured case; nothing in (a) is in its way.

**(d) As it is, documented as a limit.** No cost and no change. `docs/violation-reporting.md` already says a waiver in a
clean file is not reported; it does not say that it will waive the next violation there. It leaves a green over a
violation the rule exists to catch, excused by a reason written for another, and through `.check()` said by nothing.
That is the pass [ADR-009](../../adr/009-agent-first-failure-surfaces.md) and [ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md) exist to refuse.

**One choice inside (a): a finding at once, or a warning first.** The same build can say the stale waiver as a finding
of severity `warn`: it is in the report in every format and through every door, and the exit code does not change, so
no green run goes red and it is not a breaking change. It closes T1's silence. It does not close T2: a warning that is
not acted on leaves the comment in place. The error then follows at the next major release, as one line.

## Recommended

(a), built once in the kernel with the fact handed in by each dialect; (b) left to a proposal after the identity plans;
not (d). About eleven tasks of an hour or two, one plan, in three pull requests:

| #   | Task                                                                                                                                                                        | Size |
| --- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---- |
| 1   | The ADR (the comment half of [ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md)'s rule 1, alone), and that ADR's text pointing at it | 1    |
| 2   | Kernel: the filters take the files a rule read, read this rule's waivers in each, and say each unspent one; red first on a recorded case                                    | 2    |
| 3   | Kernel: the decided answers for the recorded cases that change, each with its record                                                                                        | 1    |
| 4–8 | The fact handed in: eess-ts; eess-md (three calls, and the mention commands' copy); eess-mermaid and eess-gherkin; eess-py; host rules                                      | 5    |
| 9   | The sabotage rows (one in the kernel, one for each dialect) and one non-vacuity fixture                                                                                     | 1    |
| 10  | This repository's own: the two stale Markdown waivers removed; the load-bearing test kept, or retired with the reason                                                       | 1    |
| 11  | The pages (`docs/violation-reporting.md`, the Python page, a migration note) and the changesets                                                                             | 1    |

Decided here, from the records, and open to being overruled: the check is the rule's and not the run's (`.check()` has
no run, and it is the only door eess-md has); the finding is the kernel's, once; "the files a rule read" is the
dialect's fact, as [ADR-013](../../adr/013-the-kernel-takes-the-fact-not-the-project.md) has it, and its exact meaning for each dialect (every file of the project, or every file
the rule selected from) is the plan's first question, measured on the two frozen plans above.

## The owner's decisions

1. **Whether a stale waiver comment turns a run red.** It is a breaking change for every package that ships it, and
   only the owner accepts one.
2. **If so, when:** as a major release now; or as a `warn` finding in the next minor release, and an error at the next
   major. The second ships the same code and breaks nothing until then.
3. **Whether the finding may be waived or declared for the two-runs case** (gap 2), or stays unsuppressable as the
   reasonless waiver's finding is. Not needed to start: it can be decided when a case is met.
4. **Whether [ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) is narrowed to what is left, or withdrawn**, once its comment half has an ADR of its own.

## Risk

- The adopters' count of stale waivers is unknown, and every one is red on the day (a) ships as an error. The mend is
  one deleted line each, and the finding names the line.
- The cost of reading waivers in every file was reasoned from a text search, not built: the prototype is task 2.
- Gap 2 may be common where a workspace runs one rule over several projects. Not measured.

## Not measured

- eess-mermaid, eess-gherkin and eess-crossvalidate: read, not run.
- eess-py and eess-md through a baseline and a diff run beyond what is said above; eess-ts's `--changed` was read in the
  kernel, not run.
- How many recorded cases change under (a).
- Any adopter's waivers.

## The reproductions

Each block below was pasted into a new empty folder and run as written, on 2026-12-28 (uv with CPython 3.13; Node
24.22.0 with npm), and the table above is what they printed. Each `check` prints the name of its case, then what the
run says, then its exit code. A is the case before the violation is written, B the case after it.

**eess-py 1.0.0**, from PyPI:

```bash
uv venv -q --python 3.13 && uv pip install -q eess-py==1.0.0
mkdir lending && : > lending/__init__.py
printf '[project]\nname = "library"\nversion = "0.1.0"\nrequires-python = ">=3.12"\n' > pyproject.toml
rules() {  # $1: what is written between the condition and .rule(), or nothing
  printf 'from eess_py import pattern, project, references\n\np = project(".")\nRULES = [\n    references(p).that().reside_in("lending/**").should().not_read("os.environ", "os.getenv")%s\n    .rule(id="lending/one-desk", because="settings are read in one place"),\n]\n' "$1" > rules.py
}
check() { echo "== $1"; .venv/bin/eess check rules.py --format terminal; echo "exit $?"; }
clean='import os\n\nSEPARATOR = os.sep\n'
rules ''
printf "$clean" > lending/loans.py

# the line waiver
printf '# eess-exclude lending/one-desk: nothing here any more\nSHELF = None\n' > lending/shelf.py
check 'line, A'
printf 'import os\n\n# eess-exclude lending/one-desk: nothing here any more\nSHELF = os.getenv("SHELF")\n' > lending/shelf.py
check 'line, B'

# the block waiver
printf '# eess-exclude-start lending/one-desk: nothing here any more\nSHELF = None\n# eess-exclude-end\n' > lending/shelf.py
check 'block, A'
printf 'import os\n\n# eess-exclude-start lending/one-desk: nothing here any more\nSHELF = os.getenv("SHELF")\n# eess-exclude-end\n' > lending/shelf.py
check 'block, B'

# control A2: the rule has a finding on another line of the waiver's file
printf 'import os\n\nDESK = os.getenv("DESK")\n\n# eess-exclude lending/one-desk: nothing here any more\nSHELF = None\n' > lending/shelf.py
check 'control A2'

# control A3: the rule has a finding in another file only
printf '# eess-exclude lending/one-desk: nothing here any more\nSHELF = None\n' > lending/shelf.py
printf 'import os\n\nSEPARATOR = os.getenv("SEPARATOR")\n' > lending/loans.py
check 'control A3'
printf "$clean" > lending/loans.py

# .excluding()
rules '.excluding(pattern(r"shelf\.py$"))'
printf 'SHELF = None\n' > lending/shelf.py
check 'excluding, A'
printf 'import os\n\nSHELF = os.getenv("SHELF")\n' > lending/shelf.py
check 'excluding, B: the only finding'
printf 'import os\n\nSEPARATOR = os.getenv("SEPARATOR")\n' > lending/loans.py
check 'excluding, B: beside another finding'
printf "$clean" > lending/loans.py
rules '.excluding(pattern(r"shelf\.py$")).expect_all_excluded()'
check 'excluding, B: declared'
```

**eess-ts 1.0.7**, from npm:

```bash
printf '{ "name": "library", "version": "0.1.0", "private": true, "type": "module" }\n' > package.json
npm install --silent --no-audit --no-fund @nielspeter/eess-ts@1.0.7 typescript@5.9
printf '{ "compilerOptions": { "module": "Node16", "moduleResolution": "Node16", "target": "ES2022", "strict": true, "noEmit": true }, "include": ["src"] }\n' > tsconfig.json
mkdir src
rules() {  # $1: the file to write; $2: what is written between the condition and .rule(), or nothing
  printf "import { project, modules, call } from '@nielspeter/eess-ts'\n\nconst p = project('tsconfig.json')\nexport default [\n  modules(p).that().resideInFolder('**/src/**').should().notContain(call('eval'))%s\n    .rule({ id: 'lending/no-eval', because: 'nothing is evaluated' }),\n]\n" "$2" > "$1"
}
check() { echo "== $1"; npx eess-ts check "${2:-arch.rules.ts}" --format terminal; echo "exit $?"; }
clean='export const SEPARATOR = "/"\n'
rules arch.rules.ts ''
printf "$clean" > src/loans.ts

# the line waiver, with a reason
printf '// eess-exclude lending/no-eval: nothing here any more\nexport const SHELF = null\n' > src/shelf.ts
check 'line, A'
printf '// eess-exclude lending/no-eval: nothing here any more\nexport const SHELF = eval("1")\n' > src/shelf.ts
check 'line, B'
echo '== line, B, --format json'; npx eess-ts check arch.rules.ts --format json; echo "exit $?"
echo '== line, B, --format github'; npx eess-ts check arch.rules.ts --format github; echo "exit $?"
# the same through .check(), as a test calls it
printf "import { project, modules, call } from '@nielspeter/eess-ts'\n\nmodules(project('tsconfig.json')).that().resideInFolder('**/src/**').should().notContain(call('eval'))\n  .rule({ id: 'lending/no-eval', because: 'nothing is evaluated' }).check()\nconsole.log('passes')\n" > check.mjs
echo '== line, B, .check()'; node check.mjs; echo "exit $?"

# the line waiver, no reason
printf '// eess-exclude lending/no-eval\nexport const SHELF = null\n' > src/shelf.ts
check 'line, no reason, A'
printf '// eess-exclude lending/no-eval\nexport const SHELF = eval("1")\n' > src/shelf.ts
check 'line, no reason, B'

# the block waiver
printf '// eess-exclude-start lending/no-eval: nothing here any more\nexport const SHELF = null\n// eess-exclude-end\n' > src/shelf.ts
check 'block, A'
printf '// eess-exclude-start lending/no-eval: nothing here any more\nexport const SHELF = eval("1")\n// eess-exclude-end\n' > src/shelf.ts
check 'block, B'

# control A2: the rule has a finding on another line of the waiver's file
printf 'export const DESK = eval("2")\n\n// eess-exclude lending/no-eval: nothing here any more\nexport const SHELF = null\n' > src/shelf.ts
check 'control A2'

# control A3: the rule has a finding in another file only
printf '// eess-exclude lending/no-eval: nothing here any more\nexport const SHELF = null\n' > src/shelf.ts
printf 'export const SEPARATOR = eval("3")\n' > src/loans.ts
check 'control A3'
printf "$clean" > src/loans.ts

# .excluding()
rules excluding.rules.ts '.excluding(/shelf\.ts/)'
printf 'export const SHELF = null\n' > src/shelf.ts
check 'excluding, A' excluding.rules.ts
printf 'export const SHELF = eval("1")\n' > src/shelf.ts
check 'excluding, B: the only finding' excluding.rules.ts
printf 'export const SEPARATOR = eval("3")\n' > src/loans.ts
check 'excluding, B: beside another finding' excluding.rules.ts
printf "$clean" > src/loans.ts
rules excluding.rules.ts '.excluding(/shelf\.ts/).expectAllExcluded()'
check 'excluding, B: declared' excluding.rules.ts
```

**eess-md 1.0.6**, from npm. It has no command line, so the rule is checked by a script, as a test would:

```bash
printf '{ "name": "library", "version": "0.1.0", "private": true, "type": "module" }\n' > package.json
npm install --silent --no-audit --no-fund @nielspeter/eess-md@1.0.6
mkdir docs
cat > check.mjs <<'EOF'
import { corpus, links } from '@nielspeter/eess-md'

const c = corpus({ roots: ['docs/**'] })
let rule = links(c).that().areInternal().should().resolve()
if (process.argv[2] === 'excluding') rule = rule.excluding(/shelf\.md/)
if (process.argv[3] === 'declared') rule = rule.expectAllExcluded()
rule.rule({ id: 'docs/links-resolve', because: 'a link opens something' }).check()
console.log('passes')
EOF
check() { echo "== $1"; node check.mjs $2 $3; echo "exit $?"; }
clean='# Loans\n\n[shelf](./shelf.md)\n'
open='<!--'; close='-->'   # kept out of this page's own text as a comment
printf "$clean" > docs/loans.md

# the line waiver, with a reason
printf "# Shelf\n\n$open eess-exclude docs/links-resolve: nothing here any more $close\n[loans](./loans.md)\n" > docs/shelf.md
check 'line, A'
printf "# Shelf\n\n$open eess-exclude docs/links-resolve: nothing here any more $close\n[gone](./gone.md)\n" > docs/shelf.md
check 'line, B'

# the line waiver, no reason
printf "# Shelf\n\n$open eess-exclude docs/links-resolve $close\n[loans](./loans.md)\n" > docs/shelf.md
check 'line, no reason, A'
printf "# Shelf\n\n$open eess-exclude docs/links-resolve $close\n[gone](./gone.md)\n" > docs/shelf.md
check 'line, no reason, B'

# the block waiver
printf "# Shelf\n\n$open eess-exclude-start docs/links-resolve: nothing here any more $close\n[loans](./loans.md)\n$open eess-exclude-end $close\n" > docs/shelf.md
check 'block, A'
printf "# Shelf\n\n$open eess-exclude-start docs/links-resolve: nothing here any more $close\n[gone](./gone.md)\n$open eess-exclude-end $close\n" > docs/shelf.md
check 'block, B'

# control A2: the rule has a finding on another line of the waiver's file
printf "# Shelf\n\n[desk](./desk.md)\n\n$open eess-exclude docs/links-resolve: nothing here any more $close\n[loans](./loans.md)\n" > docs/shelf.md
check 'control A2'

# control A3: the rule has a finding in another file only
printf "# Shelf\n\n$open eess-exclude docs/links-resolve: nothing here any more $close\n[loans](./loans.md)\n" > docs/shelf.md
printf '# Loans\n\n[shelf](./shelf.md) [desk](./desk.md)\n' > docs/loans.md
check 'control A3'
printf "$clean" > docs/loans.md

# .excluding()
printf '# Shelf\n\n[loans](./loans.md)\n' > docs/shelf.md
check 'excluding, A' excluding
printf '# Shelf\n\n[gone](./gone.md)\n' > docs/shelf.md
check 'excluding, B: the only finding' excluding
printf '# Loans\n\n[shelf](./shelf.md) [desk](./desk.md)\n' > docs/loans.md
check 'excluding, B: beside another finding' excluding
printf "$clean" > docs/loans.md
check 'excluding, B: declared' excluding declared
```

## Artefacts (outside the repository)

The folders the blocks above were run in and the two counting scripts were in a scratch folder under `~/.cache` and are
deleted. The blocks are the whole of each invented project.
