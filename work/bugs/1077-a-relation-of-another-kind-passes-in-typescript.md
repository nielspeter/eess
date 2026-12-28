# Bug 1077: a relation function that answers no list passes in TypeScript

## Status

- **State:** Draft. Measured 2026-12-28 through the built packages of
  [plan 1075](../plans/completed/1075-eess-crossvalidates-own-rule-in-python.md)'s branch and through stock eess 8595143, both run.
- **Severity:** High, if it is taken as measured: **a false pass that stock does not have**. A
  `preserveRelations()` whose `left` answers a text, or `null`, finds nothing and examines one element, where
  stock reports the relation or throws. Its `right` answering so is no pass: the left element's relations are
  then reported as missing, which for a text that is the one relation is a finding stock does not make. Reached
  from a rule file in JavaScript, and from TypeScript where the answer's type is not checked (a value typed
  `any`, `null` where `strictNullChecks` is off): the reach
  [bug 1040](./fixed/1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md) names. How many rules
  write such a function is not counted.
- **Origin:** the review of [plan 1075](../plans/completed/1075-eess-crossvalidates-own-rule-in-python.md), piece 2: what the kernel
  alone makes of an answer of another kind was measured for Python's host, and then asked of TypeScript's door.
- **Reported:** 2026-12-28
- **Scope:** `@nielspeter/eess`'s `correspondence()`: what TypeScript's host answers the kernel for a function of the
  author's (`packages/core/src/native-seam.ts`, `correspondenceJudging`).

## Symptom

One left element `a` and one right element `a`, matched by their names; `preserveRelations({ left, right: () => [] })`.

| what is answered    | stock 8595143                                             | this tree                  |
| ------------------- | --------------------------------------------------------- | -------------------------- |
| `left: () => ['x']` | `L "a" relates to "x" but its R counterpart does not`     | the same                   |
| `left: () => 'x'`   | the same finding (a text is iterated, letter by letter)   | **no finding, examined 1** |
| `left: () => null`  | throws `TypeError` (`… its return value is not iterable`) | **no finding, examined 1** |

The right side's function, the left answering `['x']` (and, in the last row, `[]`):

| what is answered                      | stock 8595143                                     | this tree                                 |
| ------------------------------------- | ------------------------------------------------- | ----------------------------------------- |
| `right: () => 'x'`                    | no finding: the text is taken as the one relation | **the finding**: the text is read as none |
| `right: () => 'xy'`                   | the finding                                       | the same                                  |
| `right: () => null`                   | the finding                                       | the same                                  |
| `right: () => null`, `left: () => []` | no finding, examined 1                            | the same                                  |

So the right side read as nothing is a finding that may be false, and never a pass.

Two more answers of another kind, neither a pass:

| what is answered                  | stock 8595143                                         | this tree                                                           |
| --------------------------------- | ----------------------------------------------------- | ------------------------------------------------------------------- |
| `identify` with `line: '3'`       | the finding, its `line` the text `'3'`                | the finding, its `line` 0: the line is lost                         |
| `keyBy: () => null` on both sides | the two elements match (`null` is `null`): no finding | refused, `rule-kind-not-ported`: "a key that is not a string: null" |

The key's refusal is stricter than stock and is not a pass; its reason names a rule kind that is not ported, which
is not what is wrong. A `matchBy` that answers `'yes'` matches in both, by its truth
([bug 1076](./1076-the-kernel-reads-a-match-that-is-not-true-as-no-match.md) is the kernel's side of that call).

## Root cause

The host makes a list of whatever a relation function answers before it sends it (`[...arrayOf(…)]`): what is no
array is an empty list, so the kernel is told the element is related to nothing. The kernel itself refuses relations
that are no list, and is never shown one.

## Fix (not designed)

Send what the function answered and let the kernel refuse it, or refuse it in the host by the function's place, as
Python's host does (`author-function-answered-no-data`). What a text answered for a list should mean (stock's
letters, or a refusal) is a decision; the recorded cases say what stock did where they hold such a call.

## Verification

- [ ] Red first through `correspondence(…).violations()`: `left: () => 'x'` and `left: () => null` each find the
      relation or refuse by name, and are never green.
- [ ] `identify`'s `line` of another kind, and a key that is no text, are refused by a reason that names the
      function.
