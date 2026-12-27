# Bug 0760: eess-py tries no more orders of the roots where seventeen test folders share two modules

## Status

- **State:** Draft
- **Severity:** Low — a cause that the author can only meet by renaming modules or by a rule for each package. It fails
  red and says why ([ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)), and no project
  measured so far has the shape.
- **Origin:** self-found · beside the fixes of the trial on a workspace ([plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md))
- **Reported:** 2026-12-17

## Symptom

Each of twenty packages has `tests/conftest.py` (`from helpers import *`) and `tests/helpers.py`, and each `tests` folder is a
root. `from conftest import H` in one of them is not known:

> too many roots hold modules of one name to try every order of them, and the first decides; give the modules names of
> their own, or set project(root=…) to a folder that holds fewer

With sixteen packages it is judged, and green. Every one of the twenty answers is harmless to the rule
(`notImport(modulesNamed("json"))`).

## Reproduction

Make the folders above with any number over sixteen, and ask the rule of one of the test files.

## Root cause

What `conftest` gives turns on which `helpers` is found, so two names are asked of. Each pair of their roots is then tried, up to
256 pairs (`MOST_PAIRS` in `native/crates/eess-py-native/src/resolve/orders.rs`), and seventeen roots of each have more.

## Fix

Not designed. Where the same roots hold both names, the first root of one is the first of the other, so one order for each root
answers all of them; only roots that hold one name and not the other need pairs.

## Verification

- [ ] Red test written first
- [ ] `the_orders_tried_give_every_answer_that_all_orders_give` holds with the shape among its roots
