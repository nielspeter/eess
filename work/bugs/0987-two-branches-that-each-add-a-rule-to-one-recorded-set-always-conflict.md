# Bug 0987: two branches that each add a rule to one recorded set always conflict

## Status

- **State:** Draft
- **Severity:** Low — no verdict is wrong: the cost is a recording made again (about 40 minutes) for each pair of branches that meet in one set.
- **Origin:** self-found · measuring where the open branches of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) conflict, 2026-12-23
- **Reported:** 2026-12-23
- **Scope:** eess-py's recorded rule sets (`native/conformance/cases/py-rules/*/cases.json`), their recorder and their runner.

## Symptom

Two branches that each add a rule to one set under `native/conformance/cases/py-rules/` cannot be merged without recording the set again,
though neither changed the other's rule. Measured on 2026-12-23 by trial merges (`git merge-tree --write-tree`) between the 11 branch heads
then ahead of `eess-py`, 55 pairs: `identity/cases.json` conflicted in 11 pairs, `cycles/cases.json` in 10, `package/cases.json` in 1. In 21
of those 22, the only conflict was in the two lines of `inputs`; the rules' names and their answers merged with no conflict.

## Reproduction

```
git merge-tree --write-tree --name-only <a branch that adds a rule to a set> <another that adds one to the same set>
```

names the set's `cases.json`, and the merged file's one conflict is:

```
<<<<<<<
  "rules.json": "b953627a…",
=======
  "rules.json": "ac817815…",
>>>>>>>
```

## Root cause

`cases.json` stamps what it was recorded from as two digests of the whole set: `"inputs": {"rules.json": <sha256 of the file>, "fixture":
<a digest of the whole tree>}` (`main` in `native/conformance/record/py/rules.py`), and `native/crates/eess-py-native/tests/rule_cases.rs`
refuses a set whose digests are not those of its files ("rules.json or the fixture is not what was recorded: record it again"). Any rule
added changes the first, any fixture file added changes the second, so two additions meet on one line. The line cannot be settled by hand
either: neither side's digest is the merged file's.

## Why it matters

The digest is a real guard and must stay one: an answer is an answer only of the inputs it was recorded from. But it is coarser than what it
guards. An added rule changes no other rule's answer, and the stamp says it changed them all.

## Fix

Not built, and not decided: a time-boxed spike first. The direction to measure: stamp each rule's answer with the digest of its own plan and
of the project root it reads, so that two added rules merge into a recording that is still, rule by rule, of its inputs. What the spike must
measure before that is a design: whether the rules added by branches read roots of their own, or share one (a file added to a shared root
may change every answer over that root, and then the fixture's half of the stamp has to stay as coarse as it is). A file for each rule, or a
sorted order, would change nothing: the answers are not what conflicts.

## Verification

- [ ] Red test written first: two copies of one set, a rule added to each, merged by git, are refused by `rule_cases.rs` today.
- [ ] The same merge is accepted, and a rule whose plan was edited without recording is still refused, as is a root whose file changed.
- [ ] A recorded answer is not edited by hand and not recorded from native at any step.
