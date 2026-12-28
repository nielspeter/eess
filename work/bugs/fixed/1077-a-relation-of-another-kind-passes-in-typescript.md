# Bug 1077: a relation function that answers no list passes in TypeScript

## Status

- **State:** Fixed — 2026-12-28, on `fix-relations-answer-of-another-kind`, with
  [bug 1076](./1076-the-kernel-reads-a-match-that-is-not-true-as-no-match.md): a function of `preserveRelations()`
  answers a list of texts, or the rule is refused by name (`value-not-data`). Before that: Draft, measured
  2026-12-28 through the built packages of [plan 1075](../../plans/completed/1075-eess-crossvalidates-own-rule-in-python.md)'s
  branch and through stock eess 8595143, both run.
- **Severity:** High, if it is taken as measured: **a false pass that stock does not have**. A
  `preserveRelations()` whose `left` answers a text, or `null`, finds nothing and examines one element, where
  stock reports the relation or throws. Its `right` answering so is no pass: the left element's relations are
  then reported as missing, which for a text that is the one relation is a finding stock does not make. Reached
  from a rule file in JavaScript, and from TypeScript where the answer's type is not checked (a value typed
  `any`, `null` where `strictNullChecks` is off): the reach
  [bug 1040](./1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md) names. How many rules
  write such a function is not counted.
- **Origin:** the review of [plan 1075](../../plans/completed/1075-eess-crossvalidates-own-rule-in-python.md), piece 2: what the kernel
  alone makes of an answer of another kind was measured for Python's host, and then asked of TypeScript's door.
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-28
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

## Fix

- **The host hands the kernel what the function answered** (`packages/core/src/native-seam.ts`, `correspondenceJudging`):
  no list is made of it. `undefined` is sent as `null`, which is no list either.
- **The kernel refuses what is no list of texts, for every host** (`native/crates/eess-kernel-native/src/host_rule.rs`,
  `relations`, `strings`, `not_taken`). It refused already, and TypeScript's host never showed it one. The refusal
  now opens with the reason a host declines an answer of another kind by, `value-not-data`
  ([ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5, the reason
  [bug 1040](./1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md) took), says what was answered and
  what the function's place takes, and `decline()` reads the reason off it as it reads `source-file-not-read`:

  ```
  eess-native declined rule "demo/related" (value-not-data): relations that are not a list: the text "x". In a correspondence, each function of `preserveRelations()` answers a list of texts for each element, an empty one for an element related to nothing. An answer of another kind is not read as none, since the rule would be judged without what it was asked of: correct the function.
  ```

- **A key that is no text** is refused by the same reason and the same sentence now; it was refused before, as
  `rule-kind-not-ported`. Stock matched two `null` keys with each other; the refusal stands, as it stood in 1.0.

What a function of `preserveRelations()` answers, each side asked alone (the other answering a list), run through
stock eess 8595143 and through this fix:

| the function answers              | stock, as `left`                             | stock, as `right`                       | now, either side            |
| --------------------------------- | -------------------------------------------- | --------------------------------------- | --------------------------- |
| a list of texts                   | compared                                     | compared                                | compared: the same          |
| `[]`                              | related to nothing                           | has no relation                         | the same                    |
| a text, `'xy'`                    | its letters, each a relation (`x`, `y`)      | the text as one relation                | refused, on purpose (below) |
| `''`                              | **related to nothing**                       | one relation that is empty              | **refused**, on purpose     |
| `null`, `undefined`               | `TypeError` (… not iterable)                 | one relation that is no text: a finding | refused                     |
| a number, `true`, `false`, `{}`   | `TypeError`                                  | one relation that is no text: a finding | refused                     |
| a `Set` of texts                  | **iterated, and compared**                   | one relation that is no text: a finding | **refused**, on purpose     |
| a list that holds no text (`[5]`) | compared as it is written (`relates to "5"`) | never equal to a text                   | refused                     |

`matchBy`, in TypeScript: read by its truth, as stock reads it, so `'yes'` and `1` match and `0` and `''` do not;
one that answers nothing (`undefined`, `null`) is refused, which
[bug 1076](./1076-the-kernel-reads-a-match-that-is-not-true-as-no-match.md) decides and says why. At the seam, where the host answers the kernel's `match`: `true` and `false` mean what
they meant, and `"yes"`, `1`, `null`, a list or an object is refused.

Three rows differ from stock on purpose, as [bug 1040](./1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md)
decided for `extract`: the type is a list of texts, and a text read by its content (its letters on one side, the
whole of it on the other) or a `Set` read by its members would be the one kind judged by what it holds. Of these,
`''` on the left and a `Set` on the left can turn a rule that stock passed into a refusal; in every release since
1.0.0 both were read as "related to nothing". No recorded case holds a relation function that answers another kind
(`native/conformance/cases/rules/eess-core/correspondence.json` holds `(l) => l.deps` and `() => []`), so no
recorded answer moves and no `decided.json` is written: this table is the decision.

### Left as it is

- **`identify` answering a `line` that is no number** still loses the line (the finding says line 0) and is not
  refused. It moves no verdict: the finding is made and names its element and file. Refusing it would turn a rule
  that is green and right, whose matched elements' lines nobody reads, into a failure; that is a change of another
  kind than this one, and a host's own check may make it (Python's does, by the function's name).
- **A refusal's reason in Python** is read off its opening as TypeScript's host reads it
  (`packages/core/python/src/eess/_engine.py`, `judged`): `value-not-data` where the kernel says so, and no longer
  `rule-kind-not-ported` for every refusal. Reached only under the host's own check, which is how its test asks it
  (`packages/core/python/tests/test_verdicts.py`).
- **Python's host** keeps its own check before the kernel's (`packages/core/python/src/eess/_kernel.py`): it names the
  function by its place and by where it is written. It is no longer the only one.

## Verification

- [x] Red first through `correspondence(…).preserveRelations(…).violations()`:
      `packages/core/tests/correspondence-answer-of-another-kind.test.ts`: 16 tests as first written, 14 of them red before the fix, and 17 now
      (the three that pin a list, an empty list and a match read by its truth were green, and are).
- [x] The right side: a text and `null` are refused whatever the left answers, where a text was a finding stock
      did not make.
- [x] The kernel's own tests (`tests/host_rule_refusals.rs`,
      `an_answer_of_another_kind_is_refused_by_the_reason_that_says_so`) and the seam's
      (`a_kernel_rule_refuses_an_answer_of_another_kind_at_the_seam`).
- [x] Each refusal broken in place once, and red: three in the kernel's reading, three in its words, and two in
      TypeScript's host (the answer made a list of again: 11 of the 17 red; the reason not read: 15 red).
- [x] Nothing recorded moved: the kernel's recorded cases (`rule_cases`, `kernel_cases`), the seam's replay against
      stock, and the TypeScript suites of the kernel, eess-crossvalidate, eess-mermaid, eess-gherkin and eess-md.
- [ ] dropped-on-purpose — `identify`'s `line` of another kind refused by a reason that names the function: left as
      it is, with why, under "Left as it is".
