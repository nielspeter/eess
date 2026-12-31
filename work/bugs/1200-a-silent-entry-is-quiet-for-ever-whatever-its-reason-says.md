# Bug 1200: a silent() entry is quiet for ever, whatever its reason says

## Status

- **State:** Draft. A limit of [ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) clause 6, recorded and not built.
- **Severity:** Medium. Such an entry excuses the next violation it matches, and the run is green; but it was declared, with a reason a
  reader can find.
- **Origin:** self-found · version 2.0 tried on copies of three projects that use eess, 2026-12-29
- **Reported:** 2026-12-29
- **Scope:** `silent(pattern, reason)` in a rule's `.excluding()`, in both hosts and every dialect.

## Symptom

An entry in `silent()` declares that it may match nothing, and why. From version 2.0 the reason is required. No run says that such an entry
matches nothing, and none can say that it matches nothing in any run, for each sees itself alone. So an entry whose reason was true once, or
never was, stays in the list, is told to nobody, and excuses the next violation it matches.

## Measured

A TypeScript adopter's rule files hold 40 entries in `silent()`, written before a reason was asked for. Judged as plain entries over all its
packages, 17 were in use in every run of their rule, 5 in some, and **18 in none**. The 18 had been written against the note that 1.x printed.
Asking for a reason does not find them: whoever upgrades and gives each a reason, without looking, has the 18 back with a text beside them.

## What stands against each mend

- A finding for an entry that matches nothing in the run is what `silent()` is there to prevent: 5 of the 40 are right to be quiet in some runs.
- Only something that sees all the runs of one rule could say it: a run over all the packages (`checkAll()`, `eess-ts check`) does, where a
  project has one. A door of a run could say of a `silent()` entry that no rule of its id used it, and the entry would then be an error there and
  quiet at a rule's own door. That would turn right entries red where the run is one job of a matrix, or one workspace of several.
- A date or a version in the declaration that runs out: a reason to look again, and a red with no change of code.

None is chosen. The upgrade text of 2.0 says to run it before writing a reason, to delete what is red everywhere and to give a reason to what
is left, which finds them once.

## Fix

- [ ] Decide whether a run that sees every rule of an id says that an entry in `silent()` was used by none, and what a matrix does then.
- [ ] Red test first, in both hosts.
