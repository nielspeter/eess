# Bug 0848: a rule's target bound only by a declined import is read as there

## Status

- **State:** Draft
- **Severity:** Medium — measured: a false green of the vacuous kind. A rule over a real call passes, while its target names nothing in
  Python, so the rule could never have failed.
- **Origin:** self-found · the re-check of pull request #401 (its F6), 2026-12-19
- **Reported:** 2026-12-19

## Symptom

```python
# declining/__init__.py
try:
    from widened.nothere import util
except ImportError:
    pass
```

`widened/__init__.py` calls `extend_path`, so `widened.nothere` is declined. Python 3.13: `import declining` succeeds, and
`hasattr(declining, 'util')` is `False`. On this branch's engine, over a file whose one call is `print("a")`:

| rule                              | engine                                                                                            |
| --------------------------------- | ------------------------------------------------------------------------------------------------- |
| `notCall("declining.util")`       | **green**: the target is read as there                                                            |
| `notCall("widened.nothere.util")` | "this rule's target not_call('widened.nothere.util') names nothing: `widened` binds no `nothere`" |

`defined.rs` counts any binding in the module's symbol table, and the import is one, whether or not it runs.
[Bug 0844](./fixed/0844-the-evaluator-reads-two-declined-shapes-otherwise-than-the-engine.md) brought the evaluator to that reading
(`is_defined`, which used to load the module), so the two agree, and the random names step (its `common.gone` target,
`native/conformance/record/py/random_names.py`) cannot see it. [ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) asks that a string naming code resolve to what the checker can
see, and that resolving to nothing be a finding. [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) asks that a reading that cannot judge say so. A target that is there only by a
binding that may not run is not known: a cause, not a pass.

## Reproduction

The reviewer's set `s_target`, its `user.py` given one call (`print("a")`), in the form of
`native/conformance/cases/py-rules/calls`.

## Root cause

A target's names are read from the symbol table, without asking whether the binding runs ([bug 0840](./fixed/0840-a-name-bound-only-where-a-condition-holds-is-read-as-bound-in-a-package-whose-path-is-read.md)'s every-way reading), or whether an
import that makes it binds anything ([bug 0842](./fixed/0842-an-import-of-what-a-found-module-lacks-is-read-as-binding.md)'s one step).

## Fix

Not designed. A target whose first binding is only an import that may not run, or one bound only on some ways, is not known, on both
sides. The generator already makes the shape (`common.gone`). The random names step then needs Python's word on the target, as it has
for a call.

## Verification

- [ ] Red test written first, by Python: `notCall("declining.util")` over a real call, as a case
- [ ] The random names step sees the shape
