# Bug 1202: the finding of a left-over entry is placed at line 1 of the rule file

## Status

- **State:** Draft. Reproduced on 2026-12-29 through `eess-ts check` and `eess check`, on the branch of version 2.0. No build: what each host knows of the place was measured, and nothing is designed.
- **Severity:** Low. No verdict moves: the finding is right, and names the rule's id and the entry as it is written. It is met by whoever upgrades to 2.0, all at once: in the trial of [ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) one project had 78 of them.
- **Origin:** self-found · the trial of version 2.0 on copies of three projects
- **Reported:** 2026-12-29

## Symptom

An entry of `.excluding()` that matches no finding is an error since [bug 1124](./fixed/1124-a-stale-exclusion-never-fails-a-rule-even-one-that-declares-all-excluded.md). A left-over waiver comment is said at the comment's own line; a left-over entry is said at the first line of the rule file, where the imports are. Here the list begins at line 5 and the rule at line 11:

```
  This exclusion excludes nothing: 'src/gone.ts' matches no finding of 'x/second'. …
  arch.rules.ts:1 — 'src/gone.ts'
  This exclusion excludes nothing: /old\.ts$/ matches no finding of 'x/second'. …
  arch.rules.ts:1 — /old\.ts$/
```

With `--format github` both are annotations of line 1. One of the projects of the trial has its list at line 23 of a file and the rule that uses it at line 223; the text of the entry is what one searches for.

The kernel makes the finding with no file, and the command gives such a finding the rule file, at line 1 (`attribute_to_rule_file`, `native/crates/eess-kernel-native/src/rule_file.rs`). That is so for every finding about a rule itself, and [proposal 039](../proposals/039-a-finding-of-a-rule-itself-is-placed-at-the-rules-line.md) asks for the rule's line there. This record is of what it does not say: an entry has a place of its own, nearer than the rule's.

## What is known of the place

**The engine: nothing.** A rule reaches it as a list of steps. An entry is a text, or a pattern with its flags, in the order written; neither it nor the step says a line.

**Where the finding is said, by door:**

| Door                             | The place                                                         |
| -------------------------------- | ----------------------------------------------------------------- |
| `eess-ts check`, `eess check`    | the rule file, line 1                                             |
| `.check()` in a test, both hosts | none in the finding; the error's own trace holds the test's line  |
| `rules_test()`                   | none in the finding; pytest names the line of `rules_test(RULES)` |

**The line of the rule's `.excluding(…)`: each host can read it as the step is called.** Measured with a stand-in for the builder, and not with eess's:

| Host                                     | What it says of a chain over several lines                                                                                                                                                                         | Cost of one reading |
| ---------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------- |
| Node 24, a `.ts` rule file by `import()` | the line of `.excluding`, from the stack of an `Error`                                                                                                                                                             | 7.4 µs              |
| the same file loaded by jiti             | the same line; the column is another                                                                                                                                                                               | not measured        |
| Python 3.13                              | the line of `.excluding("…")`, from the caller's frame. Where a list is spread (`.excluding(*ALLOWED)`), the frame names the first line of the chain, and `co_positions()` that line and the last line of the call | 0.6 µs              |

eess's Python builder reads that frame at every step already, for a chain that is left to nothing (`packages/core/python/src/eess/_written.py`).

**The line of the entry itself: no host knows it.** A text or a pattern in JavaScript or Python does not say where it was written, and a list is often made above the rule or in another file. It could only be looked for in the text of the rule file, as a literal that is the entry; one that is made up, imported, or written twice there is not found so.

## Fix

**The rule's own place is possible in both hosts,** and that is [proposal 039](../proposals/039-a-finding-of-a-rule-itself-is-placed-at-the-rules-line.md)'s to decide, with its open questions: whether the line travels in the plan, and what is said of a rule made by a helper in another file.

- [ ] Once [proposal 039](../proposals/039-a-finding-of-a-rule-itself-is-placed-at-the-rules-line.md) is ruled on: say whether an entry's finding stands at its rule's place, or at the line of that rule's `.excluding(…)`, which is nearer and costs the same reading.
- [ ] Say whether the entry's literal is looked for in the rule file, and what is said where it is not found.
