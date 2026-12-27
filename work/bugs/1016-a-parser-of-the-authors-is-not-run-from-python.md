# Bug 1016: A code-block parser of the author's is not run from Python

## Status

- **State:** Draft
- **Severity:** Low. The rule is refused by name, never passed: `rule-kind-not-ported`, "not the blocks a parse_code_blocks() call parsed".
- **Origin:** self-found · building task 85 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)
- **Reported:** 2026-12-25

## Symptom

```python
parsed = parse_code_blocks(c, language="mermaid", parser={"name": "mine", "version": "1", "canaries": [], "parse": lambda texts, options: [{"outcome": "valid"} for _ in texts]})
code_blocks(parsed).should().parse().check()      # Refused … code_blocks(): not the blocks a parse_code_blocks() call parsed
```

## Root cause

In TypeScript the host runs the parser as `parseCodeBlocks()` is called (`packages/md/src/native-functions.ts`): its canaries, its
budget and its time limit, and hands the engine each block with its verdict. Python's `parse_code_blocks()` writes the call into
the plan and runs nothing. The dispatcher of task 85 answers the calls an engine makes while it judges a rule (`test`, `evaluate`,
`apply`); this one is made by the host before any rule.

## Fix

Not built. Python needs the runner TypeScript has: the canaries first, then the blocks within the budget, each failure a finding of its own kind. `ParsedCodeBlock`'s record is generated and waits for it.

## Verification

- [ ] A parser written in Python judges the blocks of a corpus, and one that takes a canary, answers the wrong number of verdicts or runs over its budget is the finding TypeScript reports.
