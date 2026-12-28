# Bug 1076: the kernel reads a `match` answer that is not `true` as "no match"

## Status

- **State:** Fixed — 2026-12-28, on `fix-relations-answer-of-another-kind`, with
  [bug 1077](./1077-a-relation-of-another-kind-passes-in-typescript.md): the kernel refuses a `match` that is
  neither `true` nor `false`, by name. Before that: Draft, measured through the seam
  (`eess_binding.Engine.judge_with`, a library built of
  [plan 1075](../../plans/completed/1075-eess-crossvalidates-own-rule-in-python.md)'s branch), 2026-12-28.
- **Severity:** High. **A pass, and one a shipping host reached** (corrected in review, 2026-12-28): under
  `preserveRelations()` alone, a `match` answered with anything but `true` leaves no pair, nothing is compared,
  and the rule is green with `declaredEmpty`. Through TypeScript a `matchBy` that answers nothing, `undefined` as
  a function does that ends without a `return`, or `null`, was read by its truth as "no match" and reached
  exactly that; stock eess 8595143 reads it so too. Every other answer TypeScript reads by its truth and sends as
  a boolean, and Python's host refuses an answer that is no `bool` by name. At the seam the kernel's own protocol
  was lenient for every value, so the next caller inherited it.
- **Origin:** the build and the review of [plan 1075](../../plans/completed/1075-eess-crossvalidates-own-rule-in-python.md), piece 2, where the
  Python host's checks were taken out one at a time to see what the kernel alone makes of an answer.
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-28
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
'yes'` matches, in stock and here (both run). [Bug 1040](./1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md)
  mended answers of another kind in eess-crossvalidate's two presets (`entity`, `extract`); it did not touch the
  kernel's rule, whose other calls are [bug 1077](./1077-a-relation-of-another-kind-passes-in-typescript.md).
- **Python** (`packages/core/python/src/eess/_kernel.py`, `_flag`): an answer that is no `bool` refuses the rule by name
  (`author-function-answered-no-data`), at every terminal and through `eess check`; with that check taken out, the
  test `test_an_answer_of_another_kind_refuses_the_rule_and_passes_no_element_over[match]` is red.

## Root cause

`match_sides` reads an answer leniently where its neighbours refuse. What a host sends that is no boolean is a host's
mistake, and the kernel reads it as an answer.

## Fix

`match_sides` reads each value as a boolean or refuses (`matches`, `native/crates/eess-kernel-native/src/host_rule.rs`),
by the reason and the sentence [bug 1077](./1077-a-relation-of-another-kind-passes-in-typescript.md)'s refusals have:

```
value-not-data: a match that is neither true nor false: the text "yes". In a correspondence, `matchBy` answers true or false of each pair. An answer of another kind is not read as none, since the rule would be judged without what it was asked of: correct the function.
```

| `match` answers, at the seam    | before               | now                       |
| ------------------------------- | -------------------- | ------------------------- |
| `true`                          | a match              | the same                  |
| `false`                         | no match             | the same                  |
| `"yes"`, `""`, `1`, `0`, `null` | no match, in silence | refused, `value-not-data` |
| a list, an object               | no match, in silence | refused                   |

**Through TypeScript, decided in review (2026-12-28): a `matchBy` that answers nothing is refused, and nothing else
of it changes.**

| `matchBy` answers, in TypeScript | stock 8595143              | now                                       |
| -------------------------------- | -------------------------- | ----------------------------------------- |
| `true`, `'yes'`, `1`, an object  | a match, by its truth      | the same                                  |
| `false`, `''`, `0`, `NaN`        | no match, by its truth     | the same                                  |
| `undefined`, `null`              | **no match**, by its truth | **refused**, `value-not-data`, on purpose |

Why this line and no wider: a function that answers nothing has not answered, and reading that as "no" makes a pass
of no evidence ([ADR-010](../../../adr/010-a-pass-is-constructed-from-evidence.md)); a falsy value is an answer, and
stock's reading of it is kept. This one row differs from stock on purpose, and can turn a rule that stock passed
into a refusal: one whose `matchBy` falls off its end for the pairs that do not match. No recorded case holds a
`matchBy` that answers nothing, so no recorded answer moves and no `decided.json` is written: this table is the
decision, and the owner may overrule it. The host keeps what the function answered beside its reading and sends
`null` for no answer (`packages/core/src/native-seam.ts`, `correspondenceJudging`), which the kernel refuses as it
refuses any match that is no boolean. Python's host refuses first, by the function's name.

## Verification

- [x] A kernel test: `a_match_that_is_neither_true_nor_false_is_refused_and_never_no_match`
      (`tests/host_rule_refusals.rs`): `"yes"`, `""`, `1`, `0`, `null`, a list and an object are refused by name
      under `preserveRelations()` alone; `true` finds the relation and `false` is no match.
- [x] Through the seam: `a_kernel_rule_refuses_an_answer_of_another_kind_at_the_seam`
      (`native/crates/eess-seam/tests/seam/kernel.rs`), each line held to the schema.
- [x] The reading broken in place once (`*v == Value::Bool(true)` again): red.
- [x] Through TypeScript's door, red first: `undefined`, `null`, and one pair left unanswered among answered ones
      are refused (`packages/core/tests/correspondence-answer-of-another-kind.test.ts`; the three were green as
      "no match" before, and are red again with the host's line taken out); `'yes'`, `1`, `{}`, `false`, `''`, `0`
      and `NaN` are read by their truth, as before.
- [x] The kernel's recorded cases and TypeScript's suites do not move.
- [ ] dropped-on-purpose — the same under `beComplete()`: one reader serves both checks (`match_sides` is asked
      before either), so a second test would pin nothing the first does not.
