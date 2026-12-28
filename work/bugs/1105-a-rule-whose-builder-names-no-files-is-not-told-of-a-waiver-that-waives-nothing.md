# Bug 1105: a rule whose builder names no files is not told of a waiver that waives nothing

## Status

- **State:** Draft. Read at the sources on 2026-12-28, not run, and not yet true of any release: it is what
  [plan 1094](../plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md) leaves when it is built. Recorded now because
  [ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) names it under what it leaves open.
- **Severity:** High where it holds, by [bug 0836](./0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md)'s measure: a waiver left over a clean line waives a later
  violation and the run is green. How many rules it holds for is not measured.
- **Origin:** self-found · the enforcement review of [ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) and
  [plan 1094](../plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md), 2026-12-28
- **Reported:** 2026-12-28
- **Scope:** the kernel's terminal as a host calls it for a receipt its own code made: a rule written with the
  kernel's builders by hand (`definePredicate`, `defineCondition`), a binding of eess-crossvalidate (its findings
  name files of two dialects, and it ends in the kernel's own terminal with no project), and a dialect outside the
  family built on them.

## Symptom

[ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) makes a waiver comment that waives nothing a finding of the rule it names, in every file the rule's project read.
The kernel learns which files those are from the rule's source of waivers. A rule whose builder hands the kernel
its findings and nothing of its project gives the kernel no file to read beyond the findings' own, so for that rule
the measured hole is whole: a waiver in a file where the rule has no finding is read by nothing, said by nothing, and
waives the next violation that lands under it.

## Reproduction

Not run. To run once [plan 1094](../plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md)'s first pull request is built: a rule made with the kernel's builders over a
list of the author's own elements, each naming a file; case A and case B of
[spike 1092](../spikes/1092-what-a-waiver-left-over-a-clean-line-excuses-and-what-saying-so-costs.md).

## Root cause

On the Node host a builder that ends in the kernel's `TerminalBuilder` hands its receipt to the seam
(`packages/core/src/native-seam.ts`, `terminalRequest`), and the seam's source of waivers, `GivenWaivers`
(`native/crates/eess-seam/src/kernel.rs`), answers from the registered texts of the findings' files, else from the
disk. Nothing in the request names the files of a project. The family's own dialects hand theirs in under
[plan 1094](../plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md); a builder that does not is answered "handed no project", by name.

## Fix

Not decided. A builder would say which files its rule read (the member [plan 1094](../plans/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md) adds to what a dialect hands the kernel), or declare that it reads none. Whether a builder that says neither is refused, warned or left is the
question, and it is a change to what the kernel's public builders ask of an author.

## Verification

- [ ] Red first through `.check()` on a rule built by hand with the kernel's builders: case A is said.
- [ ] A builder that names no files is told so, or refused: decided with the fix.

Deferred: none
