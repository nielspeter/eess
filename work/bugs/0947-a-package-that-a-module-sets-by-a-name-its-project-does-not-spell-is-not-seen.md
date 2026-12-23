# Bug 0947: a `__package__` that a module sets by a name its project does not spell is not seen

## Status

- **State:** Draft. A known limit, accepted by the owner on 2026-12-23 with [bug 0933](./fixed/0933-every-relative-import-of-a-module-that-sets-attributes-by-a-computed-name-is-not-known.md)'s fix.
- **Severity:** Low. A false green, of forms that were not met: 30 of the 571 modules that [bug 0933](./fixed/0933-every-relative-import-of-a-module-that-sets-attributes-by-a-computed-name-is-not-known.md)'s fix frees in the 314 projects of the reviews (102,414 modules), drawn by lot,
  were read and run in a minimal copy, and none sets its own `__package__`. No file of those projects that is not Python holds the name.
- **Origin:** self-found · measuring what [bug 0933](./fixed/0933-every-relative-import-of-a-module-that-sets-attributes-by-a-computed-name-is-not-known.md)'s rule lets pass
- **Reported:** 2026-12-23

## Symptom

A module's relative import is read from its own package, and Python takes another's, on 3.12 to 3.15, where the module sets its own `__package__` by a name that nothing in the
project spells. Three kinds:

```python
setattr(me, "__pack" + "age__", "other")       # put together as it runs

for name in names_of(other):                   # copied from another module in two steps:
    setattr(me, name, getattr(other, name))    # `names_of` collects them, and this sets them

for name, value in json.load(file).items():    # read from data
    setattr(me, name, value)
```

`me` is what a call answers, a parameter, or the module by its own import of itself. Where the code works on the module's own names by an expression that says so (`globals()`,
`exec`, a frame, `sys.modules[…]`), hands a frame on, or copies the names in one function, it is a cause whatever is spelled.

## What it is held by

Three rules of the recorded set `py-rules/package`, "a gap that is known", over the modules `gap_*.py`: green today, and wrong. Their verdicts say so, so a change of any of them
is seen. The docstrings of `not_import`, `only_import` and `be_free_of_cycles` and `docs/python.md` say it to an author, with what to do: write the name out where it is set, which
makes the import a cause, or import by the module's full name, which `__package__` does not touch.

## What would close it

To know what a computed name may be: by following the value into the call that made it. That is an evaluation, which nothing in eess-py does. A narrower step is to join two texts
that stand beside a `+`; it closes the first form as it is written here and no other.

## Verification

- [ ] The three rules' verdicts, turned red first
