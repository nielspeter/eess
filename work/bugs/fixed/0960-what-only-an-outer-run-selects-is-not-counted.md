# Bug 0960: what only an outer run selects in a nested member is judged and not counted

## Status

- **State:** Fixed — 2026-12-23, on `eess-py-bug-0960`.
- **Severity:** High: a false green. `.expect_empty()` passes over an element that the rule selects. It takes a member nested in another, `runs="members"`,
  and a filter that the two runs answer otherwise.
- **Origin:** self-found, from a sabotage row of [plan 0686](../../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 58. The
  counting is task 97's.
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-23

## Symptom

A workspace whose member `apps/a` holds the member `apps/a/plugins/p`. pytest run from `apps/a` collects the plugin's tests too, so eess-py judges a
test of the plugin in both runs. `marks_x` lies in `apps/a/tests` alone:

```python
# apps/a/tests/marks_x.py
from functools import cache as mark

# apps/a/plugins/p/tests/test_p.py
from marks_x import mark


@mark
def of_p(x: int) -> None: ...
```

In the run of `apps/a`, `@mark` is `functools.cache`; the plugin's own run finds no `marks_x`. Over
`functions(project(".", runs="members")).that().have_decorator("functools.cache")`:

| the rule                                              | said                                       | should say          |
| ----------------------------------------------------- | ------------------------------------------ | ------------------- |
| `.expect_empty()`                                     | **green**                                  | red: one is there   |
| `.should().have_type_hints()`, which holds            | red, "this rule examined zero units"       | green, one examined |
| `.should().not_have_type_hints()`, which `of_p` fails | the finding, and "this rule examined zero" | the finding         |

## Root cause

`PyRule::collect` (`native/crates/eess-py-native/src/judge.rs`) judged what a run selects of the files it owns and of those it collects, and counted the first
alone, so that an element two runs select is counted once. What only the run that collects selects was counted by none.

**Why nothing was red.** The law of the runs (`native/crates/eess-py-native/tests/rule_runs.rs`) asks each run alone and combines them by hand, and by hand it
counted as the engine did, each run's own files alone: the two were wrong together. In its made workspaces, and in the runs it makes of the recorded cases, no
filter was answered otherwise by the run that collects. The reference evaluator was not wrong, for it was not asked: it judges one run (`rules.py`), and the
random comparison's own law of the runs (`random_rules.py`) makes no member nested in another, where adding up each run's own count is right.

## Fix

An element has its place among the rule's (`Element::nth`), the same in every run, and what the runs select is counted by it: once, wherever it is selected. What
a run owns and what it collects are no longer told apart when it selects, for only the count did so. In a workspace with nested members the findings of
one run now come in the walk's order, where those of the files it collects came last.

## Tests

- `packages/py/tests/test_roots.py` · `test_what_only_the_outer_run_selects_in_a_nested_member_is_examined`: the three rules above from Python, and a count over
  both members. Red before, all three.
- The law counts by hand what the runs select, each asked alone, and holds a third made workspace: a function that the outer run alone selects beside one that both do.
  How many each made workspace examines is written down beside it, so the engine and the law cannot be wrong together there. With the old counting planted, the law is red over that workspace, and over
  no recorded case.
- Three rows in `native/crates/eess-py-native/tests/sabotage.py`: the old counting, an element counted in each run that selects it, and the elements of a file
  counted as one.

No recorded answer moves: the recorded cases are judged in one run.

## Out of scope

`select` in the engine hands back two elements of one name on one line as one: [bug 0961](../0961-select-hands-back-two-elements-of-one-line-as-one.md).
