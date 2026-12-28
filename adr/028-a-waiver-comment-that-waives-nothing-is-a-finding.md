# ADR-028: A waiver comment that waives nothing is a finding

- **Status:** Proposed (2026-12-28). Decided 2026-12-28 by the coordinator under the owner's delegation; the owner
  has not read this wording and may overrule any of it. It is Accepted when the owner has read it.
- **Extends:** [ADR-009](./009-agent-first-failure-surfaces.md) · [ADR-010](./010-a-pass-is-constructed-from-evidence.md) · [ADR-021](./021-a-predicate-that-cannot-judge-a-subject-says-so.md)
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
([bug 0255](../work/bugs/fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md), for cost). A waiver in a file with no finding of its rule is never read. In this repository 2 of 26
waivers waive nothing, and nothing says so.

The question is what a rule owes a waiver that names it and waives nothing, and how much of that may arrive in a
release that is not a major one.

## Decision

**A waiver comment that names a rule and waives nothing is a finding of that rule, wherever the rule's project read
the file.** In clauses:

1. **The finding.** A line or block waiver that names a rule's id, in a file that the rule's project read, and that
   waived no finding of that rule in a run of it, is a finding of that rule at the comment's file and line. It says
   that the comment waives nothing, and its remedy is to remove it or to write it above the line it is to waive. One
   finding for each comment, for each rule it names that ran.
2. **A rule reads its waivers in every file its project read,** not only in the files its findings name. The kernel
   has no project ([ADR-013](./013-the-kernel-takes-the-fact-not-the-project.md)), so the dialect says which files those are, through the source the kernel already asks
   for a file's waivers. The kernel owns the scan, the test and the finding, once, for every dialect. A file whose text
   does not hold the directive's word is not parsed. This reverses the boundary
   [bug 0255](../work/bugs/fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md) pinned ("a sanction in a clean file is never seen").
3. **It is unsuppressable,** of the kind [ADR-021](./021-a-predicate-that-cannot-judge-a-subject-says-so.md) clause 5 names: it is about the gate's own configuration, not about
   the code. No waiver, no `.excluding()`, no baseline and no diff-aware run removes it. It goes when the comment goes,
   or when the comment waives something again.
4. **Its severity is `warn` from the release that first ships it, and `error` from the next major release.** As a
   warning it changes no verdict:
   - a command's run (`eess check`, `eess-ts check`) lists it in its report in every format, counts it as a warning,
     and exits as it did;
   - `.check()` writes it as `.warn()` writes a warning (the terminal's and the JSON form on stderr, a `warning`
     annotation in the github form) and does not throw for it;
   - `.warn()` writes it with the rule's warnings and does not escalate it;
   - `.violations()` writes it the same way and does not hand it back in its array, which is what a test asserts to be
     empty.

   From the next major release it is an error at every door, and in the array.

5. **A waiver with no reason that waives nothing is the same finding.** Where a rule already fails for it today (a
   file in which the rule has a finding: "This exclusion states no reason"), that is unchanged.
6. **What is not this finding.** A waiver whose only finding is one that no waiver may suppress stays "refused", as
   [bug 0817](../work/bugs/fixed/0817-a-waiver-over-an-unsuppressable-finding-is-called-stale.md) made it. A rule with no id is told, as today, that no comment can apply to it. A waiver of an id that no
   rule of the run holds is no rule's to say: that part of
   [bug 0836](../work/bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md) stays open.
7. **The builder's `.excluding()` is not decided here.** A pattern that matches nothing is noted in every run today,
   and whether it is a finding stays with [spike 0386](../work/spikes/0386-strings-that-name-code.md)'s ruling: its review's objection (`silent()`, a list of patterns
   shared by several rules) is about patterns in a rule file and does not reach a comment, which names one rule, in
   one file, at one line.

## Why a warning first

- **An error at once is a breaking change.** RELEASING.md names "ones where a passing build simply goes red" as what
  "actually surprises people", and from 1.0 "every breaking change is a major version". Every stale waiver an adopter
  holds would be red on the day, the finding cannot be put in a baseline or hidden by a diff run (clause 3), and how
  many adopters hold is not known: the only count is this repository's.
- **The warning closes the silence at once.** It is in the report through every door and in every format, with the
  file and line of the comment to remove, in the release after this one and not at the next major.
- **It measures what an error would cost before it costs it.** Two cases below (one rule id judged by two runs that
  differ; two rules that share an id) can make a waiver that is needed look stale. As a warning that is noise an
  adopter can report; as an error it is a red build with no remedy.
- **`.violations()` keeps its array** because tests assert it empty (the migration notes for 0.5 told adopters to),
  and an element added to it turns such a test red: the break the warning exists to avoid.

## What it leaves open

Said plainly, for none of it is closed by this decision:

- **Until the major release, a left-over waiver still excuses a later violation.** The run is green over it as before.
  What changes is that a warning names the comment from the first run after its finding went away, and that the
  waived finding and the comment are both in the report.
- **A fix and a new violation on the same line in one change.** The waiver is never stale at a run, and carries over.
  Only a waiver bound to the identity of what it waived closes this; that waits for a finding's identity to be
  settled ([plan 0346](../work/plans/0346-a-finding-is-identified-by-the-code-it-matched.md)) and is asked for by a proposal.
- **One rule id judged by two runs that differ** (two projects, two interpreters). A waiver one run needs waives
  nothing in the other. Reasoned, not measured. Whether such a waiver may be declared is decided when a case is met,
  and before the finding becomes an error.
- **Two rules that share one id.** A waiver that one of them spends waives nothing in the other's run. Today's stale
  notice has the same shape. Not measured.
- **A waiver of an id no rule of the run holds** (mistyped, or removed): clause 6.

## Why this, and not the alternatives

- **The stale notice, with a wider reach, on stderr.** It would say the same words and reach no report: not the JSON
  form, not a github annotation, not a count. [Spike 0386](../work/spikes/0386-strings-that-name-code.md) records why that is not enough for an exclusion that
  names nothing: a line on stderr is what an agent does not read.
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
- `docs/violation-reporting.md` no longer promises that a waiver in a clean file is not reported.
- A dialect's source of waivers answers one more question (which files its project read). A dialect that cannot
  answer it gives its rules no finding of this kind, and its row below says so.
- The recorded cases in which stock said the stale notice, or said nothing, are decided answers under this ADR
  (`native/conformance/SCHEMA.md`).
- This repository removes its own two waivers that waive nothing when the finding ships.

## Enforcement

| Clause                                                                                                     | Tier | Mechanism                                                                                                                                                                                                                                                                                                                                                                                                          | Status  |
| ---------------------------------------------------------------------------------------------------------- | ---- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------- |
| 1 — a waiver that names a rule and waives nothing is a finding at the comment's line, one for each comment | 2    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md). A recorded rule case for each dialect (case A of [spike 1092](../work/spikes/1092-what-a-waiver-left-over-a-clean-line-excuses-and-what-saying-so-costs.md): nothing is said today), and a sabotage row that puts back the return for a rule with no finding in `native/crates/eess-kernel-native/src/filters.rs` | pending |
| 2 — a rule reads its waivers in every file its project read; the dialect says which                        | 2    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md). One sabotage row for each dialect: its source names no file, and that dialect's case A must go green                                                                                                                                                                                                              | pending |
| 2 — a file that does not hold the directive's word is not parsed                                           | 2    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md), a test of the kernel that counts parses                                                                                                                                                                                                                                                                           | pending |
| 3 — no waiver, `.excluding()`, baseline or diff-aware run removes it                                       | 2    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md), one test for each of the four                                                                                                                                                                                                                                                                                     | pending |
| 4 — as a warning it changes no exit code, no throw and no `.violations()` array, and is in every report    | 2    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md), a test for each door and each format                                                                                                                                                                                                                                                                              | pending |
| 4 — it is an error from the next major release                                                             | 5    | A release decision: the change is one branch in the kernel's `severity_for`, made under a `major` changeset                                                                                                                                                                                                                                                                                                        | manual  |
| 5 — a waiver with no reason that waives nothing is the same finding; today's failure for it is unchanged   | 2    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md)                                                                                                                                                                                                                                                                                                                    | pending |
| 6 — a refused waiver, a rule with no id and an id no rule holds are not this finding                       | 2    | Not built: [plan 1094](../work/plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md); the first is pinned today by the kernel's test `a_waiver_over_an_unsuppressable_finding_is_refused_not_stale`                                                                                                                                                                                                     | pending |
| 7 — `.excluding()` is not decided here                                                                     | 5    | Rationale: [spike 0386](../work/spikes/0386-strings-that-name-code.md)'s ruling owns it                                                                                                                                                                                                                                                                                                                            | n/a     |
| What it leaves open                                                                                        | 5    | Rationale: nothing to enforce; each case has its home above                                                                                                                                                                                                                                                                                                                                                        | n/a     |
