# ADR-028: A waiver comment that waives nothing is a finding

- **Status:** Proposed (2026-12-28). Decided 2026-12-28 by the coordinator under the owner's delegation; the owner
  has not read this wording and may overrule any of it. It is Accepted when the owner has read it. Revised the same
  day after an architect's and an enforcement review.
- **Extends:** [ADR-009](./009-agent-first-failure-surfaces.md) · [ADR-010](./010-a-pass-is-constructed-from-evidence.md) · [ADR-021](./021-a-predicate-that-cannot-judge-a-subject-says-so.md) · [ADR-024](./024-a-claimed-files-waivers-are-read-from-its-registered-text.md)
- **Amends:** [ADR-014](./014-the-emitter-refuses-a-verdict-without-evidence.md) §5, for this one finding, until the major release clause 4 names; that ADR carries the amendment.
  [ADR-008](./008-caller-owns-reporting.md) is not touched: at the doors where the caller owns emission, nothing is written.
- **Context:** [spike 1092](../work/spikes/1092-what-a-waiver-left-over-a-clean-line-excuses-and-what-saying-so-costs.md),
  [bug 0836](../work/bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md),
  [bug 0255](../work/bugs/fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md),
  [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md)
- **Supersedes nothing.** It decides the comment half of rule 1 of
  [ADR-018](./018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md), which never bound.

## The question

A waiver comment (`eess-exclude <rule id>: <reason>` above a line, or `eess-exclude-start` to
`eess-exclude-end` around a region) excuses a finding of the rule it names. When that finding goes away and the
comment stays, nothing says so, and the comment excuses the next violation of that rule that lands under it: a pass
that rests on a reason written for something else.

[Spike 1092](../work/spikes/1092-what-a-waiver-left-over-a-clean-line-excuses-and-what-saying-so-costs.md) measured it on the released eess-py, eess-ts and eess-md, for the line and the block waiver alike.
The cause is one recorded choice: a rule reads a file's waivers only where it has a finding in that file
([bug 0255](../work/bugs/fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md), for cost). A waiver in a file with no finding of its rule is never read.

The question is what a rule owes a waiver that names it and waives nothing, and how much of that may arrive in a
release that is not a major one.

## Decision

**A waiver comment that names a rule and waives nothing is a finding of that rule, wherever the rule's project read
the file.** In clauses:

1. **The finding.** A line or block waiver that names a rule's id, in a file that the rule's project read, and that
   waived no finding of that rule in a run of it, is a finding of that rule at the comment's file and line. One
   finding for each comment, for each rule it names that ran. The kernel cannot tell why the comment waives nothing, so
   the finding names the three ways it comes about: the finding it was written for is gone; the comment is no longer
   on the line above it (or around it); or the rule does not judge this file. Its remedy for the first and the third
   is to remove the comment, and for the second to move it; removing it clears the finding in all three.
2. **A rule reads its waivers in every file its project read,** not only in the files its findings name. The kernel
   has no project ([ADR-013](./013-the-kernel-takes-the-fact-not-the-project.md)), so the rule's source of waivers says which files those are: either the files, or a
   named reason why it names none. A reason is a value of its own, so a source that was never asked, one that is
   exempt, and one whose project holds no directive are three different answers. The files are the project's own: a
   dependency's sources, which an adopter cannot edit, are not named. The kernel owns the scan, the test and the
   finding, once, for every dialect, and its parser alone decides whether a text holds a directive (a text without
   the directive's word is not parsed). A file the source names goes through [ADR-024](./024-a-claimed-files-waivers-are-read-from-its-registered-text.md)'s lookup like any other:
   nothing claimed is read from the disk. Where that lookup refuses, or the file cannot be read, for a path that no
   finding names, nothing is added in this release: it is not that ADR's error, which is for a violating file, and
   that file's waivers are not judged. This reverses the boundary
   [bug 0255](../work/bugs/fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md) pinned ("a sanction in a clean file is never seen").
3. **It is unsuppressable, and until the major release of clause 4 it is not an error.** No waiver, no `.excluding()`,
   no baseline and no diff-aware run removes it: it goes when the comment goes, or when the comment waives something
   again. That is what [ADR-021](./021-a-predicate-that-cannot-judge-a-subject-says-so.md) clause 5 asks of a finding about the gate's own configuration. But that clause, and
   [ADR-014](./014-the-emitter-refuses-a-verdict-without-evidence.md) §5, also make such a finding an error at every door ("A printed unsuppressable finding above a zero exit is
   the lie by another name"), and this one is printed above a zero exit until that release. It is a named exception,
   for this one finding and for that time, and not an instance of their kind: before the major it does not carry
   `bypassFilters`, which the family reads as "an error that rides the throw".
4. **It is a warning from the release that first ships it, and an error from the first major release of
   `@nielspeter/eess-binding` (the package that ships the kernel) after that.** As a warning it is data, and changes
   no verdict:
   - it rides the receipt as a property beside `examined`, made by the kernel's one constructor and carried by its
     one merge (the same ADR's §1 and §7). **Before the major it is never an element of a list a host reads**: the
     array a rule hands back keeps its elements and its length, so a test that asserts it empty still passes;
   - `.violations()` and `report: 'return'` hand that receipt back and write nothing: there the caller owns emission
     ([ADR-008](./008-caller-owns-reporting.md));
   - the family's emitters write it as a warning, in the caller's format, and do not throw or exit non-zero for it:
     `.check()`, `.warn()`, `reportViolations`, `finishPreset`, and a command's run (`eess check`, `eess-ts check`),
     which lists it in its report in every format and counts it as a warning;
   - under a command's run a terminal writes nothing of it and the run reports it once.

   From that major release it is an error at every door, an element of the array, and §5 holds for it. A mechanism
   holds the date: a test fails when that package's major version is past the one this shipped in while the finding is
   still a warning.

5. **A waiver with no reason that waives nothing is the same finding.** Where a rule already fails for it today (a
   file in which the rule has a finding: "This exclusion states no reason"), that is unchanged. It fails closed: the
   moment a violation lands under such a comment, today's error is what is said.
6. **What is not this finding.** A waiver whose only finding is one that no waiver may suppress stays "refused", as
   [bug 0817](../work/bugs/fixed/0817-a-waiver-over-an-unsuppressable-finding-is-called-stale.md) made it. A rule with no id is told, as today, that no comment can apply to it. A waiver of an id that no
   rule of the run holds is no rule's to say: that part of
   [bug 0836](../work/bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md) stays open.
7. **The builder's `.excluding()` is not decided here.** A pattern that matches nothing is noted in every run today,
   and whether it is a finding stays with [spike 0386](../work/spikes/0386-strings-that-name-code.md)'s ruling: its review's objection (`silent()`, a list of patterns
   shared by several rules) is about patterns in a rule file and does not reach a comment, which names one rule, in
   one file, at one line.

## Where the warning is seen

Measured 2026-12-28 on the released packages, with what the kernel writes on stderr beside a passing `.check()`
today (the notice for an exclusion that matched nothing), each runner at its default options:

- **pytest** (9.2.0, eess-py 1.0.0, through `rules_test()`): the Python host turns what the kernel writes beside a
  verdict that passed into an `ArchWarning`, and pytest lists it in its warnings summary with the test's file and
  line, and counts it ("1 passed, 1 warning"). Under `-p no:warnings` it is not shown.
- **vitest** (4.1.12, eess-ts 1.0.7): the line is printed with the passing test.
- **A command's run**: in the report, in the terminal's, the JSON and the github form.
- **`.violations()`**: nowhere unless the caller looks. The receipt holds it and the caller owns what is said. A
  caller that builds its own report reads the property, as this repository's corpus gate does.

So it is not "through every door": at the door where the caller owns emission, the caller must read it.

## Why a warning first

- **An error at once is a breaking change.** RELEASING.md names "ones where a passing build simply goes red" as what
  "actually surprises people", and from 1.0 "every breaking change is a major version". Every stale waiver an adopter
  holds would be red on the day, the finding cannot be put in a baseline or hidden by a diff run (clause 3), and how
  many adopters hold is not known: the only count is this repository's.
- **The warning ends the silence in the next release,** with the file and line of the comment, at every door that
  emits.
- **It measures what an error would cost before it costs it.** Two cases below (one rule id judged by two runs that
  differ; two rules that share an id) can make a waiver that is needed look stale. As a warning that is noise an
  adopter can report; as an error it is a red build with no remedy. The mechanism of clause 4 makes the version that
  turns it into an error red until those cases are decided.
- **The array keeps its elements** because tests assert it empty (the migration notes for 0.5 told adopters to), and
  an element added to it turns such a test red: the break the warning exists to avoid.

## What it leaves open

Said plainly, for none of it is closed by this decision:

- **Until the major release, a left-over waiver still excuses a later violation.** The run is green over it as before.
  What changes is that a warning names the comment from the first run after its finding went away.
- **A rule whose builder names no files.** A rule written by hand on the kernel's builders, a binding of
  eess-crossvalidate, or a dialect outside the family hands the kernel its findings and no project. For it the measured hole is whole, and nothing warns:
  [bug 1105](../work/bugs/1105-a-rule-whose-builder-names-no-files-is-not-told-of-a-waiver-that-waives-nothing.md).
- **A caller of `.violations()` that does not read the property** is told nothing.
- **A file whose registered text cannot be consulted, or that cannot be read,** and that no finding names: its
  waivers are not judged, and nothing says so until the major release (clause 2).
- **A fix and a new violation on the same line in one change.** The waiver is never stale at a run, and carries over.
  Only a waiver bound to the identity of what it waived closes this; that waits for a finding's identity to be
  settled ([plan 0346](../work/plans/0346-a-finding-is-identified-by-the-code-it-matched.md)) and is asked for by a proposal.
- **One rule id judged by two runs that differ** (two projects, two interpreters). A waiver one run needs waives
  nothing in the other. Reasoned, not measured. Whether such a waiver may be declared is decided before the finding
  becomes an error; the mechanism of clause 4 is what asks.
- **Two rules that share one id.** A waiver that one of them spends waives nothing in the other's run. Today's stale
  notice has the same shape. Not measured.
- **A waiver of an id no rule of the run holds** (mistyped, or removed): clause 6.

## Why this, and not the alternatives

- **The stale notice, with a wider reach, on stderr.** It would say the same words and reach no report and no
  receipt: not the JSON form, not a github annotation, not a count, nothing a caller that owns its reporting can
  read. [Spike 0386](../work/spikes/0386-strings-that-name-code.md) records why that is not enough for an exclusion that names nothing.
- **Written on stderr from `.violations()`.** The first draft of this ADR. It is the kernel emitting where the caller
  owns emission ([ADR-008](./008-caller-owns-reporting.md)), in no format the caller chose, once for each call, and in no document a caller that
  emits JSON writes.
- **An element of the array with severity `warn`.** A test that asserts the array empty goes red: a break.
- **A waiver bound to what it waived when written.** It needs a new part of the directive in every dialect, which
  nobody writes by hand, and rests on an identity that [bug 0159](../work/bugs/0159-violation-identities-collide-across-distinct-findings.md) and
  [bug 0338](../work/bugs/0338-a-match-with-no-enclosing-declaration-has-a-positional-identity.md) show is not settled. It leaves every stale waiver in place, told to nobody.
- **The behaviour documented as a limit.** It leaves a green over a violation the rule exists to catch, which is the
  pass [ADR-009](./009-agent-first-failure-surfaces.md) and [ADR-010](./010-a-pass-is-constructed-from-evidence.md) refuse.
- **The run, not the rule, says it.** `.check()` has no run, and it is the only door eess-md has. The rule says it,
  as it says its stale notice today.

## Consequences

- [ADR-018](./018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) is narrowed: the comment half of its rule 1 is this ADR's, and its Status says so. Its `.excluding()` half and
  its rules 2 to 4 stay as they were, not ready to rule.
- [ADR-014](./014-the-emitter-refuses-a-verdict-without-evidence.md) carries an amendment section for §5; the receipt gains one property.
- `docs/violation-reporting.md` no longer promises that a waiver in a clean file is not reported.
- A source of waivers answers one more question (which files its project read, or why it names none). Each source
  that names none has a row below.
- The recorded cases in which stock said the stale notice, or said nothing, are decided answers under this ADR
  (`native/conformance/SCHEMA.md`).

## Enforcement

| Clause                                                                                                                                                                         | Tier | Mechanism                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | Status  |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------- |
| 1 — a waiver that names a rule and waives nothing is a finding at the comment's line, one for each comment                                                                     | 2    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md). A test through each dialect's public door (case A of [spike 1092](../work/spikes/1092-what-a-waiver-left-over-a-clean-line-excuses-and-what-saying-so-costs.md): nothing is said today), and a sabotage row that puts back the return for a rule with no finding in `native/crates/eess-kernel-native/src/filters.rs`, which must turn those tests red                                                           | pending |
| 1 — the finding names the three ways, and removing the comment clears it in each                                                                                               | 2    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md), a test for each way (the finding fixed; the comment a line away; a file the rule does not judge)                                                                                                                                                                                                                                                                                                                 | pending |
| 2 — a rule reads its waivers in **every** file its project read                                                                                                                | 2    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md). Case A with two clean files, one of which the rule's selectors do not choose; two sabotage rows for each dialect, "the source names no file" and "the source names only the first file", each of which must turn that dialect's test red                                                                                                                                                                         | pending |
| 2 — a source answers with the files or a named reason, and a reason is not "no files"                                                                                          | 1    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md). The answer is a type of two cases with no default, so a source that does not answer does not compile; a test of the kernel that a named reason gives no finding and is not read as an empty list                                                                                                                                                                                                                 | pending |
| 2 — eess-mermaid's source names none: it reads no waiver comment, so none can be spent or stale                                                                                | 2    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md), the reason "reads no comment", pinned by a test                                                                                                                                                                                                                                                                                                                                                                  | pending |
| 2 — the kernel's own source for a receipt with no project names none: a rule built by hand, and eess-crossvalidate's bindings                                                  | 2    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md), the reason "handed no project", pinned by a test. The hole it leaves is [bug 1105](../work/bugs/1105-a-rule-whose-builder-names-no-files-is-not-told-of-a-waiver-that-waives-nothing.md)                                                                                                                                                                                                                         | pending |
| 2 — a text without the directive's word is not parsed; a dependency's sources are not named                                                                                    | 2    | The word: the parser's own test in `native/crates/eess-kernel-native/src/exclusion_comments.rs` (it returns at once for a text without it), which runs today. The dependency: not built, [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md)                                                                                                                                                                                                                                     | pending |
| 2 — a source-named file is looked up as [ADR-024](./024-a-claimed-files-waivers-are-read-from-its-registered-text.md) says; a refusal for a path no finding names adds nothing | 2    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md). A text corpus (case A and case B), and a test of the kernel that a refused lookup of a source-named file adds no finding and reads no disk                                                                                                                                                                                                                                                                       | pending |
| 3 — no waiver, `.excluding()`, baseline or diff-aware run removes it; before the major it carries no `bypassFilters`                                                           | 2    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md), one test for each of the four, each with its filter present and removing a finding, read on the receipt at `.violations()` and in what `.check()` writes, on both hosts (the property is handed back and written even where a terminal drops the evidence because a filter made a new array); and one that a finding with `bypassFilters` in the array is still an error after it crossed the seam and came back | pending |
| 4 — before the major it is a property of the receipt and never an element of a list a host reads; no exit code, throw or length changes                                        | 2    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md), a test for each door and each format; this repository's corpus gate fails on a non-empty property, and a non-vacuity row asserts its exit code                                                                                                                                                                                                                                                                   | pending |
| 4 — `.violations()` writes nothing; each emitter writes it once, and under a command's run the run does                                                                        | 2    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md), a test for each format that a rule file's own `.check()` under a run writes nothing and the run's report holds it once                                                                                                                                                                                                                                                                                           | pending |
| 4 — under pytest and under vitest, a passing test shows the comment's file and line                                                                                            | 2    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md), a test that runs each runner at its default options on case A and reads what it prints                                                                                                                                                                                                                                                                                                                           | pending |
| 4 — it is an error from the first major release of `@nielspeter/eess-binding` after the one that ships it                                                                      | 2    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md). The comparison is a function of a version string, tested to pass for `1.x` and to fail for `2.0.0` and for a version it cannot parse; a test hands it the version in `packages/binding/package.json`, and fails where it cannot read one. Its failure names this ADR and the two-runs case to be decided first                                                                                                   | pending |
| 5 — a waiver with no reason that waives nothing is the same finding; today's failure for it is unchanged                                                                       | 2    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md), a test in `packages/py/tests/test_waivers.py` that such a comment in a clean file is the warning and that a violation then under it is today's error                                                                                                                                                                                                                                                             | pending |
| 6 — a refused waiver, a rule with no id and an id no rule holds are not this finding                                                                                           | 2    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md); the first is pinned today by the kernel's test `a_waiver_over_an_unsuppressable_finding_is_refused_not_stale`                                                                                                                                                                                                                                                                                                    | pending |
| 7 — `.excluding()` is not decided here                                                                                                                                         | 5    | Rationale: [spike 0386](../work/spikes/0386-strings-that-name-code.md)'s ruling owns it                                                                                                                                                                                                                                                                                                                                                                                                                           | n/a     |
| What it leaves open                                                                                                                                                            | 5    | Rationale: nothing to enforce; each case has its home above                                                                                                                                                                                                                                                                                                                                                                                                                                                       | n/a     |
