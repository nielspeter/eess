# Proposal 039 — a finding of a rule itself is placed at the rule's line

**State:** Draft — filed 2026-12-28, not reviewed. Surveyed in the kernel and in Python's runtime; measured on eess-py 1.0.0; no design spiked.
**Priority:** Low — no verdict moves. A finding about a rule (a name that names nothing, a selection that is empty) is right and red, names the rule by its id, and points at line 1 of a rule file that may hold many rules.
**Origin:** inbound · the trial of eess-py 1.0.0 on a second Python adopter, 2026-12-28; verified here on an invented project, and read in the kernel, where it is the family's and not eess-py's.
**Affects:** the kernel's command (`attribute_to_rule_file`, `native/crates/eess-kernel-native/src/rule_file.rs`), and so `eess check` and `eess-ts check`; each host's builders, which would have to say where a rule was written.

## Problem

A finding about the code is placed in the code. A finding about a rule itself has no place in the code, and the command
gives it the rule file, at line 1. In a rule file of thirteen rules the reader is sent to the first line and finds the
rule by searching for its id; a rule with no id is "(no id)". An editor that jumps to `file:line`, and GitHub's
annotation of a pull request, both land on the import lines.

## Evidence

Measured 2026-12-28 on eess-py 1.0.0 (from PyPI, Python 3.13). A rule file of three rules, the second at line 10 with a
misspelt name, the third at line 15 with a folder that is not there:

```
  Rule: app/misspelt — calls that reside in 'app/**' should not call 'catalog.titles.off'
  this rule's target not_call("catalog.titles.off") names nothing: `catalog.titles` binds no `off`
  rules_fault.py:1 — app/misspelt

  Rule: app/no-such-folder — modules that reside in 'app/domain/**' should not import modules named 'sqlite3'
  this rule declared .expect_non_empty() but examined zero units — …
  rules_fault.py:1 — app/no-such-folder
```

Both messages were right the first time; both are placed at line 1 of the rule file.

A fault of the rule file itself is placed where it is. The same run, with a call Python refuses at line 5:

```
  This rule file could not be evaluated, so its rules enforced nothing in this run: TypeError: … (at rules_two.py:5).
  rules_two.py:5 — rules_two.py
```

The survey:

- It is the kernel's, for every dialect and both hosts: "a finding with no file of its own is given the rule file, at
  line 1" (`attribute_to_rule_file`, `native/crates/eess-kernel-native/src/rule_file.rs:165`), which
  `packages/ts/src/cli/rule-file-findings.ts` calls for `eess-ts check`. It was built so that such a finding has a place
  at all ([plan 0147](../plans/completed/0147-copy-the-eess-ts-bound-delta-from-ts-archunit.md)). So this is no defect
  of eess-py: it does what the family does.
- Python's runtime already reads where a chain was written, for another purpose: `packages/core/python/src/eess/_written.py`
  finds the author's frame and line to tell a chain that was never ended. A rule's plan carries no line today.
- A baseline does not hold these findings ("what cannot be judged is in no baseline", `docs/python.md`), so their place
  is in no identity that would move.

## Proposed API

No new word for an author. A rule knows the file and line where its terminal (`.rule()`, `.check()`) was written, and a
finding of the rule itself, which has no file of its own, is placed there. Where the line is not known, line 1 as today.

## Alternatives considered

- **Leave it:** the id finds the rule. True for a rule that has one, in a file a person searches. Not for an annotation.
- **Say the line in the message only,** and keep the place: half of it, and the half a tool does not read.

## Acceptance criteria

- **A rule's own finding is at the rule's line.** The second rule of the file above is reported at its own line, in
  `terminal`, `json` and `github` formats. Break class: the line of another rule of the file (the first, or the last
  one written), which a test with one rule cannot see: the fixture holds three.
- **A rule built in a helper** (a function of another module that returns the rule) is placed in the rule file, at the
  line that put it in `RULES`, or at line 1: never in a file the command was not given, unless that is decided.
- **Nothing that identifies a finding moves:** baselines and `.excluding()` match as before. Break class: a finding
  accepted yesterday is new today because its rule moved down a line.
- **Both hosts,** or the difference is recorded: a finding of `eess-ts check` and of `eess check` for the same fault are
  placed alike.

## Open questions

- Where the line comes from in TypeScript: a stack read at the terminal costs time for each rule, and
  [ADR-015](../../adr/015-the-kernel-extends-resolution-never-execution.md) loads rule files in ways whose stacks differ.
- Whether the plan carries it (then it is in the recorded cases' plans, and every recorded plan moves) or it travels
  beside the plan.
- A rule under pytest (`rules_test(RULES)`): the test's place, or the rule's.

## Scope

Where a rule's own finding is placed. Not: what the finding says, the "(no id)" case, or the count "1 of 0 rules
failing" ([bug 0200](../bugs/0200-a-failing-rule-file-reports-one-of-zero-rules.md)).
