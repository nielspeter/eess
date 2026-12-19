# Bug 0848: a rule's target bound only by a declined import is read as there

## Status

- **State:** Fixed — 2026-12-19, on the branch `eess-py-bindings-2`: a target the project's module binds only on some ways is not known, on both sides.
- **Severity:** Medium — measured: a false green of the vacuous kind. A rule over a real call passes, while its target names nothing in
  Python, so the rule could never have failed.
- **Origin:** self-found · the re-check of pull request #401 (its F6), 2026-12-19
- **Reported:** 2026-12-19 · **Fixed:** 2026-12-19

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
[Bug 0844](./0844-the-evaluator-reads-two-declined-shapes-otherwise-than-the-engine.md) brought the evaluator to that reading
(`is_defined`, which used to load the module), so the two agree, and the random names step (its `common.gone` target,
`native/conformance/record/py/random_names.py`) cannot see it. [ADR-018](../../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) asks that a string naming code resolve to what the checker can
see, and that resolving to nothing be a finding. [ADR-021](../../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) asks that a reading that cannot judge say so. A target that is there only by a
binding that may not run is not known: a cause, not a pass.

## Reproduction

The reviewer's set `s_target`, its `user.py` given one call (`print("a")`), in the form of
`native/conformance/cases/py-rules/calls`.

## Root cause

A target's names were read from the module's symbol table (`holding` in `native/crates/eess-py-native/src/defined.rs`, and
`is_defined` in `native/conformance/record/py/rules.py` since
[bug 0844](./0844-the-evaluator-reads-two-declined-shapes-otherwise-than-the-engine.md)). Whether the binding runs was not asked.

## Fix

A target that its module, one of the project's, binds by its own statements only on some ways through it is not known, a cause: "whether
the target notCall('declining.util') names anything is not known: `declining` binds `util` only on some ways through it". The ways are
those of [bug 0840](./0840-a-name-bound-only-where-a-condition-holds-is-read-as-bound-in-a-package-whose-path-is-read.md)'s
`binds_on_every_way`: under a condition, by an import under a `try` whose handler binds nothing, or taken away again. A name a
function's `global` or a `:=` sets is read as bound, as everywhere else. Installed code is not asked: the decided case "an installed
name bound under a condition: not said to be nothing" keeps it green. Both sides change alike, and the reading moves only toward not
known.

**A `for` reading, tried and dropped.** The pull request first counted a `for` over a written, non-empty list, tuple or set as
binding what its body binds, so that `stepped.ran` (`for step in [str.upper]: ran = step`), which Python binds, would not gain a cause.
The review of #402 showed what that misses. A `break`, a `continue`, a `return`, a `raise` or a handled exception before the binding
leaves the name unbound, and an import of it passed `onlyImport` where Python raises ImportError. That reading fed [bug 0840](./0840-a-name-bound-only-where-a-condition-holds-is-read-as-bound-in-a-package-whose-path-is-read.md)'s
import-taking reading too. It is dropped, and a loop binds on some ways only, as before. `stepped.ran` keeps its cause, and the decided
answer says so.

**Recorded answers that move**, each decided by Python:

- in `calls`, "a target a package binds only by an import its own path may serve": a cause now, where it was green (this record's shape:
  Python has no `declining.util`);
- in `calls`, "names that give each other, asked for by the module's own": the violations stand, and a cause joins them, since `order`
  binds `getenv` only under `if os.environ:`. Whether that runs turns on the environment, so the target is not known. Its verdict
  written by hand says so now.
- in `calls`, "a name that a loop gives a module's, and another module's of the same word": the violation stands, and a cause joins it,
  since `stepped` binds `ran` only in a loop's body. Its verdict says so.

**Cases:**

- in `calls`, "a target a package binds only under a condition" (`if not __name__: util = 1`; Python has no `cond_target.util`), and "a
  target bound only after a break in a loop over a written sequence" (Python has no `brk_target.util`);
- in `cycles`, the review's three loops over a written sequence with a `break`, a `continue` and a conditional `break` before the binding.
  Each is a cause, where Python raises ImportError.

**Generator:** `INITS` and `ANY` make a loop over a written sequence that binds the name only after a `break` or a `continue`. With the
dropped `for` reading, Python's run stops the evaluator on seven projects of seeds 8481 to 8484 (among them 8481/43 and 8482/2); on the
fix, six pass. The seventh, 8484/23, is the base's own: a module that imports a name from itself as it runs, bound above only under a
condition. `common` binds `cond` only under a condition, beside `gone`, and a `notCall` asks for both
(`native/conformance/record/py/random_rules.py`, `random_names.py`). With this reading taken out of the evaluator, seed 848's names
step differs in all of its 10 projects; on the fix, in none.

**Sabotage row:** "defined: a target bound only on some ways is read as there".

## Verification

- [x] Red test written first, by Python: `notCall("declining.util")` over a real call, which the committed evaluator and engine read
      green while Python has no `declining.util`.
- [x] The random names step sees the shape: seed 848.

Deferred: none
