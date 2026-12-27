# Bug 0746: eess-py passes a cycle through a package spread over two roots

## Status

- **State:** Draft
- **Severity:** Medium — a forbidden import, or a cycle, passes in silence. It takes a package that adds a second
  root's folder to its own `__path__` (`pkgutil.extend_path`), and a module name that both of its folders hold.
- **Origin:** self-found · the random projects of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s tasks 38 and 39, seed 261216
- **Reported:** 2026-12-17

## Symptom

Roots `a` and `b`. Each holds `ns/__init__.py` with `__path__ = extend_path(__path__, __name__)`, and each holds
`ns/x.py`. `b/ns/y.py` says `from .x import X`. Python finds `ns` in `a`, loads `ns.y` through the path that
`extend_path` gives it, and `.x` is then `a/ns/x.py`.

- `notImport(files("a/ns/x.py"))`, asked of `b/ns/y.py`: green, no cause. The same rule for `b/ns/x.py` is red.
- With `from . import y` in `a/ns/x.py`, Python raises `cannot import name 'X' from partially initialized module
'ns.x'`, and `beFreeOfCycles()` is green.

Without the second `x.py` both are a cause, which names the package's `__path__`.

## Reproduction

```bash
python3.12 native/conformance/record/py/random_rules.py python3.12 --projects 1600 --seed 261216 --number 432
```

Since this record the oracle leaves the shape out (`fails_as_a_cycle` in
`native/conformance/record/py/rules.py`), so take that line out to see it.

## Root cause

A file's relative import is read under the orders of the roots that load the file. With `a` first, `ns` is
`a/ns`, which sets its own path, so whether `b/ns/y.py` is `ns.y` there is not known, and that order is left
out. Under the one that is left, `b` first, `.x` is `b/ns/x.py`, and it is said for certain. The engine
(`that_load` in `native/crates/eess-py-native/src/resolve/orders.rs`) and the reference evaluator read it alike.

## Fix

Not designed. An order in which a package over the file may take it by its own path is one more way to read the
file's relative imports, and it is not known: a cause where the rule's verdict could depend on it. What that does on
real packages has to be measured first, for Google's and other legacy namespace packages are made so.

## Verification

- [ ] Red test written first
- [ ] The oracle's exception for the shape is gone, and the random project above differs in nothing
