# Bug 0961: select hands back two elements of one line as one

## Status

- **State:** Draft. Measured; not built.
- **Severity:** Low: no builder of eess-py asks the engine to select yet, so no author can reach it. A door that does would hand back fewer elements than the rule
  judges.
- **Origin:** self-found, fixing [bug 0960](./fixed/0960-what-only-an-outer-run-selects-is-not-counted.md)
- **Reported:** 2026-12-23

## Symptom

```python
def f(x): return x


f(f(1))
f(1); f(2)
```

`calls(p)` over it, asked of the engine with `"select": true`, answers two elements: `f` at line 4 and `f` at line 5. The same rule judged examines
four.

## Root cause

`PyRule::selection` (`native/crates/eess-py-native/src/judge.rs`) leaves out an element that another run has handed back already, and knows it by its name, its file and its
line, which two calls on one line share. The reference evaluator (`native/conformance/record/py/rules.py`, `select`) keeps both, and no recorded selection holds two such, so the comparison
does not see it.

It also looks through all it has kept for each element, so the time grows with the square of what is selected.

## Fix

To know an element by its place among the rule's (`Element::nth`, which [bug 0960](./fixed/0960-what-only-an-outer-run-selects-is-not-counted.md) added). To settle with it: which
name an element has that two runs name otherwise, for a module may. And a recorded selection of two calls on one line.
