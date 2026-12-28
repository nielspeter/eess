# Bug 0836: a reasonless waiver that waives nothing is reported by no rule

## Status

- **State:** Draft — recorded 2026-12-19 from the enforcement review of the pull request that fixed
  [bug 0815](./fixed/0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md),
  which measured it through the built `eess-ts check`.
- **Severity:** Low — no false green: the waiver suppresses nothing, so every finding it might have
  been meant for is still reported. It leaves a dead directive with no reason in place, and nothing
  in the run says so.
- **Origin:** self-found · the enforcement review of the fix of
  [bug 0815](./fixed/0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md)
  (its finding 4). That fix made a reasonless waiver the finding of the rule it names only; before it,
  another rule with a finding in the file reported this case, by accident and under the wrong id.
- **Reported:** 2026-12-19

## Symptom

A waiver with no reason gives no finding and no stale notice where:

- its id names no rule in the run (a rule in another rule file, a removed rule, a glob such as
  `demo/*`, which ids never are);
- its id is mistyped;
- the rule it names has no finding in that file.

The review's probes: `p01`, `p02`, `p03` and `p10`. The corpus gate's recorded mutation case 169
(`native/conformance/cases/gates/corpus.json`, a reasonless waiver of `corpus/pointers-resolve` over a
line with no pointer) is one too.

A waiver with a reason in the same places is just as silent: the stale notice is said only by the
rule a waiver names, and only for a file that rule reads because it has a finding there. So this is
the stale notice's reach, for both kinds of waiver.

**Seen again, 2026-12-28, in eess-py** (the adoption of eess-py 1.0.0 in a second Python adopter's project; measured here on
the released package with an invented project). A waiver with a reason, `# eess-exclude lending/one-desk: nothing here
any more`, above a line the rule finds nothing on:

- in a file where the rule has no finding: nothing is said, exit 0;
- in a file where the rule has a finding on another line, the stale notice:

  ```
  [eess] Exclusion comment for 'lending/one-desk' at lending/loans.py:5 suppressed nothing. It may be stale, or out of reach: …
  ```

So the reach is as said above, for a Python host too. The adopter's document tells its readers to delete the comment
with the fix, and nothing checks that they did: the comment waits for the next finding on that line and waives it with
a reason written for another.

## Reproduction

Not yet a test. Through the built `eess-ts check`: one rule `demo/a` over `src/a.ts`, whose line 1 is
`// eess-exclude demo/typo` above a call `demo/a` bans. The run fails on the call, and nothing names
line 1.

## Root cause

`stale_said` and `undocumented_findings` (`native/crates/eess-kernel-native/src/filters.rs`) each
speak only of the waivers of the rule being filtered, in the files that rule's findings name. A waiver
whose id no rule in the run holds, or whose rule reads no finding in its file, is no rule's to say.

## Fix

Not decided. It needs a place that sees every rule of the run (the run's summary, as the
comment-suppression list already is), which no single rule's filters are. Whether a waiver of an id
the run does not hold is a finding, a notice, or out of scope where rules are split across rule files
run separately, is the question.

## Verification

- [ ] Red first through `eess-ts check`: a waiver of an id no rule in the run holds is named.

Deferred: none
