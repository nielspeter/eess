# Bug 1059: a type declared by a call taken of a call that imports is asked for a type hint

## Status

- **State:** Draft. Measured by a review; not designed.
- **Severity:** Low. A finding that Python's reading contradicts, never a pass: the rule is red where the same code written with an import statement is green. Over the 314 projects of the corpus, by `ast`: 34 assignments in 10 projects have a call taken of such a call for a value, none of them a call that declares a type (`loads` 21 times, `extend_path` 5), and no class has such a base.
- **Origin:** review · pull request #473 (its S3), on the fix of [bug 1012](fixed/1012-a-call-that-imports-by-name-used-in-its-own-expression-passes.md)
- **Reported:** 2026-12-27
- **Scope:** eess-py: `variables(p).should().have_type_hints()`, for a variable whose value is a call taken of `__import__(…)` or `import_module(…)`, and for the members of a class whose base is taken so.

## Symptom

```python
T = __import__("typing").TypeVar("T")


class E(__import__("enum").Enum):
    A = 1
```

`variables(p).should().have_type_hints()` finds "`T` has no type hint" and "`E.A` has no type hint". Written as
`import typing` and `typing.TypeVar("T")`, and `import enum` and `class E(enum.Enum)`, both pass: a name whose value
declares a type, and the members of an enumeration, are not asked for a hint. Unchanged by pull request #473, on its base
as on its head.

## Root cause

What makes a variable and what a class has for a base are names only where the expression is a dotted name
(`Collector::name_at`, `native/crates/eess-py-native/src/facts.rs`). What is taken of a call is none there, on purpose:
giving the four subjects of `name_at` the name traded 17 said causes of the corpus under `have_decorator` for silence
([bug 1012](fixed/1012-a-call-that-imports-by-name-used-in-its-own-expression-passes.md), "Fix"). So the maker is unknown and the base no enumeration, and the rule asks for the hint.

## Fix (not designed)

The name only where the call is one that imports a module by a name written out (the fact `held` resolves), and "no
name" otherwise: that keeps the causes of `have_decorator` and gives these two their module. The review of pull request
#473 names the same for a decorator and a handler's type.

## Verification

- [ ] When fixed: both forms pass as their statements do, in a recorded rule of the `variables` set; `@Plugin("x").register()` under `have_decorator` is still the cause "is no name".
