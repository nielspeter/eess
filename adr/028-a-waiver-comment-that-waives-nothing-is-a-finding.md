# ADR-028: A waiver comment that waives nothing is a finding

- **Status:** Proposed (2026-12-28). That it is an error at every door from the release that ships it is the
  owner's decision of 2026-12-28, in the owner's words as the coordinator relayed them: "dont we agree that a 'waiver
  comment' make no sense if the code chages and should be an error?" and "a 'warning' can and will be ignored by a ai
  agent". It replaces the coordinator's earlier decision under the owner's delegation, a warning until a major
  release, which this text held until that day. The owner has not read this wording; it is Accepted when they have:
  "What the owner is asked to read", at the end, lists what the coordinator decided under the owner's delegation.
- **Extends:** [ADR-009](./009-agent-first-failure-surfaces.md) · [ADR-010](./010-a-pass-is-constructed-from-evidence.md) · [ADR-021](./021-a-predicate-that-cannot-judge-a-subject-says-so.md) · [ADR-024](./024-a-claimed-files-waivers-are-read-from-its-registered-text.md)
- **Context:** [spike 1092](../work/spikes/1092-what-a-waiver-left-over-a-clean-line-excuses-and-what-saying-so-costs.md),
  [bug 0836](../work/bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md),
  [bug 0255](../work/bugs/fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md),
  [plan 1094](../work/plans/completed/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md)
- **Supersedes nothing.** It decides the comment half of rule 1 of
  [ADR-018](./018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md), which never bound.
  [ADR-014](./014-the-emitter-refuses-a-verdict-without-evidence.md) and [ADR-008](./008-caller-owns-reporting.md) are followed as they are written, and neither is amended.

## The question

A waiver comment (`eess-exclude <rule id>: <reason>` above a line, or `eess-exclude-start` to
`eess-exclude-end` around a region) excuses a finding of the rule it names. When that finding goes away and the
comment stays, nothing says so, and the comment excuses the next violation of that rule that lands under it: a pass
that rests on a reason written for something else.

[Spike 1092](../work/spikes/1092-what-a-waiver-left-over-a-clean-line-excuses-and-what-saying-so-costs.md) measured it on the released eess-py, eess-ts and eess-md, for the line and the block waiver alike.
The cause is one recorded choice: a rule reads a file's waivers only where it has a finding in that file
([bug 0255](../work/bugs/fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md), for cost). A waiver in a file with no finding of its rule is never read.

The question is what a rule owes a waiver that names it and waives nothing.

## Decision

**A waiver comment that names a rule and waives nothing is a finding of that rule, an error, wherever the rule's
project read the file.** In clauses:

1. **The finding.** A line or block waiver that names a rule's id, in a file that the rule's project read, and that
   waived no finding of that rule in a run of it, is a finding of that rule at the comment's file and line. One
   finding for each comment, for each rule it names that judged (clause 7 says what two rules of one id do). The
   kernel cannot tell why the comment waives nothing, so the finding names the ways it comes about: the finding it was
   written for is gone; the comment is no longer on the line above it (or around it); the rule does not judge this
   file; and, where the rule has an `.excluding()`, that exclusion takes the finding first. Its remedy is to remove
   the comment, and for the second to move it; removing it clears the finding in each.

   **A rule that did not judge says nothing of its waivers.** Where the rule carries a configuration finding of its own
   (a selector that matches nothing, nothing examined and no `.expectEmpty()`, a subject it could not judge, every
   finding excluded), or was refused, or threw, what it left unread may be what its waivers waive. The finding would
   tell an author to delete a comment that is in use, with the reason it records, and an agent does what a `Fix:` line
   says. The run is red for the rule's own finding; once that is mended, each waiver that waives nothing is said.

2. **A rule reads its waivers in every file its project read,** not only in the files its findings name. The kernel
   has no project ([ADR-013](./013-the-kernel-takes-the-fact-not-the-project.md)), so the rule's source of waivers says which files those are: either the files, or a
   named reason why it names none. A reason is a value of its own, so a source that was never asked, one that is
   exempt, and one whose project holds no directive are three different answers. **The files are the project's own: those
   under the project's own folder.** For eess-py that is the project's root. For eess-ts it is the nearest folder, at or
   above the `tsconfig.json`'s, that holds a `package.json`, else the `tsconfig.json`'s own; a root `tsconfig.json` over
   every package therefore covers them all, and `workspace()` has the folder of each project it was given. For eess-md the
   project is the corpus, every document of it, frozen ones too. A file outside it is one an import brought in: a dependency's source, or a neighbouring package's, whose waivers are that
   package's rules' to answer for. It is read for waivers only where the rule has a finding in it, as before this ADR.
   The kernel owns the scan, the test and the finding, once, for every dialect, and its parser alone decides whether a
   text holds a directive (a text without the directive's word is not parsed). A file the source names goes through [ADR-024](./024-a-claimed-files-waivers-are-read-from-its-registered-text.md)'s lookup like any other:
   nothing claimed is read from the disk. Where that lookup refuses, or the file cannot be read, for a path that no
   finding names, nothing is added: it is not that ADR's error, which is for a violating file, and that file's
   waivers are not judged. This reverses the boundary
   [bug 0255](../work/bugs/fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md) pinned ("a sanction in a clean file is never seen").
   Within that folder the files are the project's, not those the rule selects: a waiver for a rule in a file that rule
   does not judge waives nothing, the project's author can remove it, and left there it waives the next violation the
   day a selector widens or the file comes into reach.
3. **It is unsuppressable, and an error.** It is a finding about the gate's own configuration, of the kind
   [ADR-021](./021-a-predicate-that-cannot-judge-a-subject-says-so.md) clause 5 names, and it leaves by every door as [ADR-014](./014-the-emitter-refuses-a-verdict-without-evidence.md) §5 says such a finding does: it carries
   `bypassFilters`; it is an element of the array a rule hands back; it rides the throw; `.warn()` cannot soften it;
   no waiver, no `.excluding()`, no baseline and no diff-aware run removes it. It goes when the comment goes, or when
   the comment waives something again.
4. **A waiver with no reason that waives nothing is this finding, and this one alone.** Until now a waiver with no
   reason was always said as "This exclusion states no reason … it is silently suppressing a real finding", which is
   false of one that suppresses nothing ([bug 0837](../work/bugs/fixed/0837-a-reasonless-waivers-finding-says-it-suppresses-a-real-finding-when-it-suppresses-nothing.md)). One comment is one finding: the one that says to remove it. A waiver
   with no reason that does waive a finding is the error it was.
5. **What is not this finding.** A waiver whose only finding is one that no waiver may suppress stays "refused", as
   [bug 0817](../work/bugs/fixed/0817-a-waiver-over-an-unsuppressable-finding-is-called-stale.md) made it. A rule with no id is told, as today, that no comment can apply to it. A waiver of an id that no
   rule of the run holds is no rule's to say: that part of
   [bug 0836](../work/bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md) stays open.
6. **The builder's `.excluding()` is not decided here.** A pattern that matches nothing is noted in every run today,
   and whether it is a finding stays with [spike 0386](../work/spikes/0386-strings-that-name-code.md)'s ruling: its review's objection (`silent()`, a list of patterns
   shared by several rules) is about patterns in a rule file and does not reach a comment, which names one rule, in
   one file, at one line. It is the next question ([bug 1124](../work/bugs/1124-a-stale-exclusion-never-fails-a-rule-even-one-that-declares-all-excluded.md)), and clause 7's fold, a rule's own finding settled where
   the whole run is seen, is the likely shape of its answer.
7. **Two rules that share one id.** Where a door sees the whole run (the end of a command, `checkAll`, a preset's
   end; and `collectViolations`, which hands several rules' findings on), a waiver that any rule of its id spent in the run is in use: the finding another rule of that id made of it is
   dropped there, once every rule has waived what it waives, and one that none of them spent is said once. None is said
   there for an id of which any rule did not judge (clause 1), nor for any id where a rule file of the run did not load
   or gave no rules, for which ids it holds is not known; the one that a rule file itself stopped at is said. Where a
   door sees one rule (`.check()`, `.warn()`, `.violations()`, `rules_test()`, a script that reads one rule's
   findings), the rule is taken to be the only holder of its id: the finding is said, and its remedy holds the way out
   for that case, to check the rules that share the id together or to give each an id of its own. A rule alone cannot
   know what another waived; that asymmetry between a rule's door and a run's is the one
   [bug 0537](../work/bugs/0537-eess-md-alone-has-no-run-level-services.md) records of the other run-level services. It is a red that names its remedy, and never a green that hides one.
   A preset of the family's own needs this: `embeddedDiagramsMatchCode` is two rules of one id (each diagram parses; each
   that does matches the code), and a waiver the second uses would be an error of the first.

## Why an error, and at once

- **A claim about code that is no longer true is false, not weaker.** A waiver says "this rule's finding here is
  accepted, for this reason". With no finding there, the comment asserts something of the code that the code does not
  bear out, and it will be read as true by whoever writes the next line under it.
- **A warning is what an agent ignores.** [ADR-009](./009-agent-first-failure-surfaces.md): a check that cannot fail is worth less than no check. Said as a
  warning, the comment stayed where it was and still excused the next violation; the hole was named and left open.
- **A run that rested on such a comment rested on a false claim.** That it turns red is the fix. RELEASING.md's rule
  for it: "A fix that makes a wrongly green run red is not a break". The release that ships it says in the adopter's
  words that a check that was green can turn red, for whom, and what to do: delete the comment.

## What it closes, and what it leaves open

**Closed, where a rule's source names its files:** a waiver left over a mended line can no longer excuse a later
violation in silence. The run is red from the first run after the finding went away, until the comment is removed.

Left open, said plainly:

- **A rule whose builder names no files.** A builder of the author's own (a class that extends `TerminalBuilder`), a
  binding of eess-crossvalidate, or a dialect outside the family hands the kernel its findings and no project. There a waiver is
  read only in the files the rule's findings name, so one in a file with no finding of the rule is read by nothing,
  as before: [bug 1105](../work/bugs/1105-a-rule-whose-builder-names-no-files-is-not-told-of-a-waiver-that-waives-nothing.md).
- **A waiver of ours in a neighbour's file.** A rule of package `a` that reaches the sources of package `b` through an
  import, judges them, and was once waived there: with the finding gone, the comment is in `b`'s file, `b` has no rule
  of that id, and no run says it (clause 2). It is said where one project covers both packages.
- **A file whose registered text cannot be consulted, or that cannot be read,** and that no finding names: its
  waivers are not judged (clause 2).
- **A fix and a new violation on the same line in one change.** The waiver is never without a finding at a run, and
  carries over to a violation it was not written for. Only a waiver bound to the identity of what it waived closes
  this; that waits for a finding's identity to be settled ([plan 0346](../work/plans/0346-a-finding-is-identified-by-the-code-it-matched.md)) and is asked for by a proposal.
- **One rule id judged by two runs that differ,** over the same files (two `tsconfig.json`s of one package, two
  interpreters). A waiver one run needs waives nothing in the other, which is then red. Two remedies: check both in one
  run, where there is one that holds both, or give the two rules two ids. Two packages of one repository were such a
  case, measured in the review of 2026-12-29 (`a` importing `b`'s sources, a shared rule file: `a`'s right green turned
  red, and its remedy would have turned `b` red); clause 2's own folder is what keeps them apart.
- **Two rules that share one id, each checked alone** (clause 7): the waiver one of them uses is an error of the other,
  which says what to do. This repository shares an id twice, on purpose, and both are judged where the run is seen
  (`arch.rules.ts` by `eess-ts check`; `scripts/check-corpus.mjs` through `finishPreset`), so neither is met by it, nor
  is the one preset of the family whose rules share one (clause 7).
- **What was spent, in a process that outlives a run.** A preset's end reads what the rules of its process have spent
  since the last run began (`checkAll` and the commands begin one). A file changed and judged again in the same
  process, through a preset alone, may be answered by what was true before. Reasoned, not measured.
- **A waiver of an id no rule of the run holds** (mistyped, or removed): clause 5.

## Why this, and not the alternatives

- **A warning until a major release.** This ADR's own first decision. It needed the finding to be data beside the
  array and never in it, an exception to [ADR-014](./014-the-emitter-refuses-a-verdict-without-evidence.md) §5, and a test to hold the later date; and it left the hole open
  in between. The owner's two sentences above are why it is not this.
- **The stale notice, with a wider reach, on stderr.** It reaches no report and no receipt, and is what the family
  already knows is not read ([spike 0386](../work/spikes/0386-strings-that-name-code.md)).
- **A waiver bound to what it waived when written.** It needs a new part of the directive in every dialect, which
  nobody writes by hand, and rests on an identity that [bug 0159](../work/bugs/0159-violation-identities-collide-across-distinct-findings.md) and
  [bug 0338](../work/bugs/0338-a-match-with-no-enclosing-declaration-has-a-positional-identity.md) show is not settled. It leaves every stale waiver in place, told to nobody.
- **The behaviour documented as a limit.** It leaves a green over a violation the rule exists to catch, which is the
  pass [ADR-009](./009-agent-first-failure-surfaces.md) and [ADR-010](./010-a-pass-is-constructed-from-evidence.md) refuse.
- **The run, not the rule, says it.** `.check()` has no run, and it is the only door eess-md has. The rule says it.

## Consequences

- [ADR-018](./018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) is narrowed: the comment half of its rule 1 is this ADR's, and its Status says so. Its `.excluding()` half and
  its rules 2 to 4 stay as they were, not ready to rule.
- The notice "Exclusion comment for '…' at …:N suppressed nothing" is no longer said: where it was, the finding is.
- `docs/violation-reporting.md` no longer promises that a waiver in a clean file is not reported: it says the finding, its
  ways, its remedy, and what is not said.
- A source of waivers answers one more question (which files its project read, or why it names none). Each source
  that names none has a row below.
- The recorded cases in which stock said the notice, or said nothing, are decided answers under
  [bug 0836](../work/bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md), which this ADR decides (`native/conformance/SCHEMA.md`).
- A test project that several tests share, each building one rule of the same id over files of its own, holds waivers that
  are not the other tests' rules': they need an id each, or a project each. Stock's own suite had two such.

## What the owner is asked to read

Decided by the coordinator under the owner's delegation, 2026-12-28 and 29, and each can be overruled. The fourth is
not decided: it is the owner's.

1. **A waiver in a file its rule does not judge is an error** (clause 2), though the comment may once have been right
   there. The narrower choice, to read only the files a rule selects, leaves the comment to waive a violation later. A
   file outside the project's own folder is not read for it.
2. **Two rules of one id checked apart: such a run was right, and is red after the upgrade** (clause 7). A rule checked
   alone (two pytest tests, two `.check()` calls) is taken as the only holder of its id, so the waiver one of them uses is
   an error of the other. Nothing was wrong with that project, and no comment was left over in it: RELEASING.md's rule
   about a _wrongly_ green run does not cover it. The way out, which the finding names: check the two together
   (`checkAll()`, one rule file under a command, a preset), or give each an id of its own. On Node eess-md has no
   command and no `checkAll` ([bug 0537](../work/bugs/0537-eess-md-alone-has-no-run-level-services.md)): its rules are ended together only by the kernel's
   `finishPreset(mergeCollectResults(…))`, which this repository's own gates use.
3. **A waiver with no reason that waives nothing is one error** (clause 4), the one that says to remove it.
4. **Which version it ships in: the owner's to say.** For a project with a comment left over, RELEASING.md's rule of
   2026-12-28 holds: "A fix that makes a wrongly green run red is not a break", so a `minor`, and it is red on the day it
   upgrades. For item 2's project the run was rightly green, and that rule does not reach it: the rule as written would
   make that a break, and a break is a `major`. The changeset is written as a `minor` and says item 2 in its own
   paragraph; it is changed if the owner says so.
5. **`.excluding()` is left for its own decision** (clause 6, [bug 1124](../work/bugs/1124-a-stale-exclusion-never-fails-a-rule-even-one-that-declares-all-excluded.md)).

## Enforcement

| Clause                                                                                                                                                                                                       | Tier | Mechanism                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | Status |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------ |
| 1 — a waiver that names a rule and waives nothing is a finding at the comment's line, one for each comment                                                                                                   | 2    | `packages/py/tests/test_waivers.py` (the clean file, the block, beside a finding); `packages/ts/tests/integration/a-waiver-that-waives-nothing.test.ts`; `packages/md/tests/a-waiver-that-waives-nothing.test.ts` and `packages/md/python/tests/test_md_judged.py`, each at `.check()`, `.warn()` and `.violations()`; the kernel's tests in `native/crates/eess-kernel-native/src/filters.rs`; the sabotage row "a rule with no finding reads none" in `native/crates/eess-py-native/tests/sabotage.py`                                                                                                                                                                                                                                                                                                                                                                                                                                      | gated  |
| 1 — the finding names the ways, an exclusion of the rule among them where it has one, and removing the comment clears it in each                                                                             | 2    | `packages/py/tests/test_waivers.py`, one test for each of three ways (the finding fixed; the comment a line away; a file the rule does not judge); the exclusion: `packages/ts/tests/integration/a-waiver-that-waives-nothing.test.ts` · `it('that an exclusion of the rule takes the finding under it first, where the rule has one')` and the row "an exclusion that takes the finding first not named"                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | gated  |
| 1 — a rule that did not judge says nothing of its waivers, whatever kept it from judging                                                                                                                     | 2    | `packages/ts/tests/integration/a-waiver-that-waives-nothing.test.ts` · `it('a selector that matches nothing is the finding, and not the waivers it left unread')` · `it('a subject the rule could not judge is the finding, whatever its waivers met elsewhere')`; `packages/py/tests/test_waivers.py`; the kernel's test in `native/crates/eess-kernel-native/src/filters.rs`; the rows "said by a rule that did not judge" and "every file read for a rule that did not judge" in `native/crates/eess-py-native/tests/sabotage.py`                                                                                                                                                                                                                                                                                                                                                                                                          | gated  |
| 2 — a rule reads its waivers in **every** file its project read                                                                                                                                              | 2    | For each dialect a test with a clean file that the rule's selectors do not choose: the three suites above; in the engines `native/crates/eess-py-native/src/judge.rs`, `native/crates/eess-ts-native/src/serve.rs`, and for eess-md, whose engine names its documents to the terminal of another, `native/crates/eess-md-native/src/cmd/serve.rs` and `native/crates/eess-seam/src/kernel.rs`; the rows "names no file", "names only its first" of each, and "the documents left out of …"                                                                                                                                                                                                                                                                                                                                                                                                                                                    | gated  |
| 2 — a source answers with the files or a named reason, and a reason is not "no files"                                                                                                                        | 1    | The answer is a type of two cases, and the method has no default, so a source that does not answer does not compile. Tested in `native/crates/eess-kernel-native/src/filters.rs`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | gated  |
| 2 — eess-mermaid's source names none, and eess-gherkin has none to name: the kernel reads no waiver comment in their files                                                                                   | 2    | eess-mermaid's answers "reads no comment". A test in each engine (`native/crates/eess-mermaid-native/src/rules.rs`, `native/crates/eess-gherkin-native/src/builder.rs`): a `.mmd` and a `.feature` file with the directive in each spelling hold none, and it fails the day the kernel reads one                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | gated  |
| 2 — the kernel's own source for a receipt with no project names none: a builder of the author's own, and eess-crossvalidate's bindings                                                                       | 2    | Its source answers "handed no project" in `native/crates/eess-kernel-native/src/filters.rs`. The hole it leaves is [bug 1105](../work/bugs/1105-a-rule-whose-builder-names-no-files-is-not-told-of-a-waiver-that-waives-nothing.md). A terminal whose rule names no files reads as before: the test in `native/crates/eess-seam/src/kernel.rs`. eess-md-native's own gate commands, which no host calls, answer that they replay a gate as it was recorded                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | gated  |
| 2 — a text without the directive's word is not parsed                                                                                                                                                        | 2    | The parser's own test in `native/crates/eess-kernel-native/src/exclusion_comments.rs` (it returns at once for a text without it)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | gated  |
| 2 — the files are those under the project's own folder: no dependency's, and no neighbouring package's that an import brought in; a file outside it is read where the rule has a finding in it               | 2    | `packages/ts/tests/integration/a-waiver-that-waives-nothing.test.ts` · `it('not in the source of a dependency, which no author of the project can edit')`; two packages of one repository, one importing the other: `packages/ts/tests/integration/a-waiver-that-waives-nothing.test.ts` · `it('a waiver left there is the finding of the package that holds it, and of a root project over both')` · `it('a waiver there is read where the rule has a finding in that file, as before')`; the engine's test in `native/crates/eess-ts-native/src/serve.rs`; the rows "a dependency's source named", "a neighbouring package's source named" and "only the files under the tsconfig's own folder named". eess-py reads no file outside its root                                                                                                                                                                                               | gated  |
| 2 — a source-named file is looked up as [ADR-024](./024-a-claimed-files-waivers-are-read-from-its-registered-text.md) says; a refusal for a path no finding names adds nothing                               | 2    | The kernel's test that a refused lookup of a source-named file adds no finding and reads no disk, and its row; a corpus of texts, whose documents are on no disk: `packages/md/tests/a-waiver-that-waives-nothing.test.ts`, each case on disk and of texts, and the row "the registered text of a file a rule says not asked for"                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | gated  |
| 3 — it is an error at every door, and no waiver, `.excluding()`, baseline, diff-aware run or `.warn()` removes it                                                                                            | 2    | `packages/py/tests/test_waivers.py`: `.check()` and `.warn()` raise, `eess check` exits 1 in three formats, pytest fails the rule's test and names the comment, an exclusion and a baseline that are present do not remove it; the row "a finding a waiver or a warning softens"                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | gated  |
| 4 — a waiver with no reason that waives nothing is this finding alone                                                                                                                                        | 2    | The kernel's test and its row "one with no reason said twice"; `packages/py/tests/test_waivers.py`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | gated  |
| 5 — a refused waiver, a rule with no id and an id no rule holds are not this finding                                                                                                                         | 2    | The kernel's tests `a_waiver_over_an_unsuppressable_finding_is_refused_not_stale` and `a_refused_waiver_is_not_a_waiver_that_waives_nothing`, and the row "a refused waiver made a finding"                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | gated  |
| 6 — `.excluding()` is not decided here                                                                                                                                                                       | 5    | Rationale: [spike 0386](../work/spikes/0386-strings-that-name-code.md)'s ruling owns it                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | n/a    |
| 7 — where the run is seen, a waiver any rule of its id spent is in use, one none spent is said once, and none is said of an id of which a rule did not judge; a rule checked alone says it, with the way out | 2    | `packages/ts/tests/integration/a-waiver-that-waives-nothing.test.ts` · `it('where the whole run is seen, a waiver that a rule of its id spent is in use, whichever is judged first')` · `it('a rule checked alone is taken as the only one of its id, and says what to do where it is not')`; `packages/py/tests/test_waivers.py`; the kernel's tests of a run, a baseline and a fix (`native/crates/eess-kernel-native/src/cli.rs`) and of a preset (`native/crates/eess-kernel-native/src/report.rs`); `packages/ts/tests/cli/a-waiver-is-judged-by-the-rule-it-names.test.ts` · `it('nor where a rule file of the run did not load, whose rules are not known')`; `packages/ts/tests/integration/a-waiver-that-waives-nothing.test.ts` · `it('…and at the end of a run none is said for an id of which one rule did not judge')`; the rows "stale waivers: … in use" and "… not heard" in `native/crates/eess-py-native/tests/sabotage.py` | gated  |
| What it leaves open                                                                                                                                                                                          | 5    | Rationale: nothing to enforce; each case has its home above                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | n/a    |
