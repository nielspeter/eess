# Bug 0990: no gate holds that a value keeps the folder it was made in

## Status

- **State:** Draft — read, not measured as a failure: no entry point is in this state today (the review looked
  for one and found none), 2026-12-23; no gate designed in code, nothing built.
- **Severity:** Medium — an enforcement gap for a rule whose breach is a **false green**
  ([bug 0971](./fixed/0971-a-rule-answers-for-another-folder-after-the-process-changes-folder.md)): the next
  making call that reads a relative path and does not keep its folder is green in every existing test.
- **Origin:** the enforcement review of pull request #443
  ([bug 0971](./fixed/0971-a-rule-answers-for-another-folder-after-the-process-changes-folder.md)), its S3.
- **Reported:** 2026-12-23

## Symptom

"A value keeps the folder it was made in" is a rule of the family since
[bug 0971](./fixed/0971-a-rule-answers-for-another-folder-after-the-process-changes-folder.md). What holds it is
one test file for each entry point that existed then: `project()` and `workspace()`, `features()`, `diagram()`,
`corpus()` given to a binding, and the rule files of the two command lines. Nothing asks it of an entry point
that does not exist yet. A recorded step's folder is optional (`packages/core/src/native-seam.ts:45`), so the
types do not ask either: a new making call that records a relative path as written (a sixth dialect, a second
way to read a diagram, a builder in another host language) compiles, passes every suite, and answers for the
folder the process stands in.

## Reproduction

By reading. Take `made` off the step `features()` records (`packages/gherkin/src/native.ts:123`): only
`packages/gherkin/tests/a-set-keeps-its-folder.test.ts` and the eess-crossvalidate test are red, because they
name `features()`. For an entry point no test names, nothing is.

## Root cause

The rule was fixed where it was broken, one making call at a time, and written down in a bug record. It is in
no ADR, so it has no Enforcement row, and no test walks the entry points.

## Fix

Not built. What would hold it, in the family's own terms:

- **A clause with an Enforcement row.**
  [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) decides that the
  engine makes a value again from its recorded call; the clause "and that call leads to the same files from any
  folder" belongs beside it, tier 2, citing the tests. A static rule cannot see which argument of a call is a
  path, so tier 1 would claim more than it checks.
- **One test over every making call, not one per call.** A list of the exported entry points that take a path
  or a folder, each with how to make its value in a folder and a rule that is red there; the test makes each in
  `a`, judges it from `b` and from an empty folder, and fails for an exported entry point that takes a path and
  is not in the list. The list of exported functions per dialect is already extracted on the branch `eess-py`
  (`native/api/*.json`,
  [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md)), which is what "every" can be read
  from; on `main` it would be read from each package's entry.
- **The other hosts.** The same list drives the same test for each host language's builders
  ([plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)).

Smaller, from the same review: `argsFromHere`'s `|| '.'` (a path whose target is the folder the process
stands in) has no test; and the in-folder plan of `project('tsconfig.json')` changed spelling with
[bug 0971](./fixed/0971-a-rule-answers-for-another-folder-after-the-process-changes-folder.md) (the resolved
path), which no recorded case covers (0 of 5,605 hold a relative path): a pinned test of the in-folder output
would hold it.

## Verification

- [ ] Decided: the clause, its ADR and its tier.
- [ ] The test over every making call, red for a making call that leaves its folder out (a sabotage row).
- [ ] A test of the path whose target is the folder the process stands in.

Deferred: none
