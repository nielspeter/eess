# Bug 1061: an annotation taken of a call that imports `typing` is not read as `Any`

## Status

- **State:** Draft. A known limit, stated in `docs/python.md`; not built.
- **Severity:** A false pass on source as written, met nowhere in the corpus, and not owed before the release (the owner, 2026-12-27): `refuse_any` is green over an annotation that is `typing.Any`. By `ast`, no annotation of the 314 projects holds what is taken of such a call.
- **Origin:** review · pull request #473 (its point 5, read from the source there and run here), on the fix of [bug 1012](fixed/1012-a-call-that-imports-by-name-used-in-its-own-expression-passes.md)
- **Reported:** 2026-12-27
- **Scope:** eess-py: `have_type_hints(refuse_any=True)` of functions and of variables.

## Symptom

```python
x: __import__("typing").Any = 1


def f(a: __import__("typing").Any) -> __import__("typing").Any: ...
```

`variables(p).should().have_type_hints(refuse_any=True)` and the same of `functions(p)` pass: examined 1 each, no finding,
no cause. Written `x: typing.Any` after `import typing`, they find "`x` has only `Any` for its type hint" and "`f` has only
`Any` for `a`, its return". As before pull request #473, which kept the answer on purpose: its first run read every
annotation taken of any call whose last name is `Any` as `Any` (`typing.cast(int, t).Any`), two recorded rules red.

## Root cause

`hints::is_any` (`native/crates/eess-py-native/src/hints.rs`) reads an annotation's dotted name by its last part, and
what is taken of a call is no name of a type there.

## Fix (not designed)

`Any` where the call is one that imports `typing` or `typing_extensions` by a name written out, asked in the one place
that asks which function a call is of (`imports::held_import`); nothing for any other call, as now.

## Verification

- [ ] When fixed: red first through `.check()`; a recorded rule in the `hints` set beside the one that pins `typing.cast(int, t).Any`; a sabotage row.
