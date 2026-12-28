---
'@nielspeter/eess': minor
'eess-py': minor
---

eess-py: `and_()`, `or_()` and `not_()` over predicates of your own (`define_predicate()`), imported from `eess_py`. The kernel judges each combination: a "no" decides `and_()` and a "yes" decides `or_()`, whatever another function could not judge (`CannotJudge`); where none decides, what could not be judged fails the rule at that element, under `not_()` too. Each function is asked in the order written, once of an element, and none after the one that decided. A rule that took the three from `eess` was refused before (``satisfy() was given a function with `chain` ``).

`eess` for Python gains `eess.internal.Combining`, the plan writer of a dialect whose engine reads no combination, which eess-py now needs: the two are installed together. Nothing an npm consumer of `@nielspeter/eess` can observe changes.
