# Bug 1060: what is taken of a named expression that imports by name passes

## Status

- **State:** Draft. A known limit, stated in `docs/python.md`; not built.
- **Severity:** A false pass on source as written, met nowhere in the corpus, and not owed before the release (the owner, 2026-12-27): a forbidden call is not found and nothing says so. By `ast`, no place of the 314 projects takes something of a `:=` whose value is such a call.
- **Origin:** review · pull request #473 (its small findings), on the fix of [bug 1012](fixed/1012-a-call-that-imports-by-name-used-in-its-own-expression-passes.md)
- **Reported:** 2026-12-27
- **Scope:** eess-py: `not_call`, `not_read`, for what is taken of `(name := call)` in the expression itself.

## Symptom

```python
import importlib

(k := importlib.import_module("m")).fetch("X")
```

With `m.fetch` being `os.getenv`, `calls(p).should().not_call("os.getenv")` passes over the line: examined 2, no finding,
no cause. `k.fetch("X")` on the next line is the finding, for the name is given the call.

## Root cause

A call and a read are facts with a name where what is called or read is a dotted name, or since
[bug 1012](fixed/1012-a-call-that-imports-by-name-used-in-its-own-expression-passes.md) what is taken of a call of one
(`dotted_parts`, `native/crates/eess-py-native/src/facts.rs`). What is taken of a named expression is neither.

## Fix (not designed)

What is taken of `(k := value)` is what is taken of `k` there: the name's own parts, read where the expression ends.
Whether that is one more arm of `dotted_parts`, in the engine and by CPython's `ast` in the oracle, is the design.

## Verification

- [ ] When fixed: red first through `.check()`; a recorded rule in the `calls` set's `runs` root, so Python's own run holds it; the fact in `py-facts`; a sabotage row.
