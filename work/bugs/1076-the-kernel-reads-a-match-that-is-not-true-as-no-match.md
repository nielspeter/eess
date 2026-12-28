# Bug 1076: the kernel reads a `match` answer that is not `true` as "no match"

## Status

- **State:** Draft. Measured through the seam (`eess_binding.Engine.judge_with`, a library built of
  [plan 1075](../plans/completed/1075-eess-crossvalidates-own-rule-in-python.md)'s branch), 2026-12-28.
- **Severity:** Medium. **A pass through the seam where no host guards it**, measured below: under
  `preserveRelations()` alone, a `match` answered with anything but `true` leaves no pair, nothing is compared,
  and the rule is green with `declaredEmpty`. No host that ships shows it to an author today: TypeScript's
  reads the function's answer by its truth before it answers the kernel, and Python's refuses an answer that is
  no `bool` by name. It is the kernel's own protocol that is lenient, so the next caller of the seam inherits
  it, and so does either host the day its guard is changed.
- **Origin:** the build and the review of [plan 1075](../plans/completed/1075-eess-crossvalidates-own-rule-in-python.md), piece 2, where the
  Python host's checks were taken out one at a time to see what the kernel alone makes of an answer.
- **Reported:** 2026-12-28
- **Scope:** the kernel's `rule` op of a `correspondence()` with `matchBy` (`native/crates/eess-kernel-native/src/host_rule.rs`,
  `match_sides`).

## Symptom

The kernel asks the host whether each pair matches (`{"call": "match", "pairs"}`) and is answered `{"values"}`, one
for each pair. It reads `*v == Value::Bool(true)`: every other value is "no match", and nothing is refused. Beside
it, a key that is no text is refused ("a key that is not a string"), and so are relations that are no list.

One left element, one right, `matchBy`, and `preserveRelations()` as the only check; the left element is related to
`x` and its counterpart to nothing. The host answers every pair with the value below.

| `match` answers | the kernel's line                                                                        |
| --------------- | ---------------------------------------------------------------------------------------- |
| `true`          | one finding (`L "a" relates to "x" but its R counterpart does not`), examined 1          |
| `"yes"`         | `{"judged": true, "violations": [], "evidence": {"examined": 0, "declaredEmpty": true}}` |
| `1`             | the same: no finding, nothing examined, declared empty                                   |
| `null`          | the same                                                                                 |

Under `beComplete()` the same reading is loud and wrong the other way: every element is reported as having no
counterpart.

## What each host does today

- **TypeScript** (`packages/core/src/native-seam.ts`, `correspondenceJudging`, `matchedRead`): the function's answer is
  read by its truth in JavaScript, as stock eess 8595143 reads it, and the kernel is sent booleans. `matchBy: () =>
'yes'` matches, in stock and here (both run). [Bug 1040](./fixed/1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md)
  mended answers of another kind in eess-crossvalidate's two presets (`entity`, `extract`); it did not touch the
  kernel's rule, whose other calls are [bug 1077](./1077-a-relation-of-another-kind-passes-in-typescript.md).
- **Python** (`packages/core/python/src/eess/_kernel.py`, `_flag`): an answer that is no `bool` refuses the rule by name
  (`author-function-answered-no-data`), at every terminal and through `eess check`; with that check taken out, the
  test `test_an_answer_of_another_kind_refuses_the_rule_and_passes_no_element_over[match]` is red.

## Root cause

`match_sides` reads an answer leniently where its neighbours refuse. What a host sends that is no boolean is a host's
mistake, and the kernel reads it as an answer.

## Fix (not designed)

Refuse a `match` value that is no boolean, by name, as a key that is no text is refused. Whether a host that reads
truth itself (TypeScript's) stays as it is, is not in question: it sends booleans.

## Verification

- [ ] A kernel test: `match` answered `"yes"`, `1` and `null` is refused by name, under `preserveRelations()` alone
      and under `beComplete()`.
- [ ] The kernel's recorded cases and TypeScript's suites do not move.
