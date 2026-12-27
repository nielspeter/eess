# Bug 0766: eess-py calls a name dead that a package gives the name of its module

## Status

- **State:** Draft
- **Severity:** Low — a finding that is not true and that nothing waives, beside the right ones. The same function asked for by the module
  that defines it (`pkg.run.run`) has none.
- **Origin:** self-found · [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 93, writing its cases; older than that
  task
- **Reported:** 2026-12-17

## Symptom

`pkg/__init__.py` says `from .run import run`, and `pkg/run.py` defines the function `run`. `notCall("pkg.run")` finds the call of `run()`
in another module, which is right, and says besides: "this rule's target notCall('pkg.run') names nothing: `pkg.run` is a module,
which nothing calls". In Python `pkg.run` is the function.

`notRead("pkg.run")` has no such finding, for a module may be read. `haveDecorator` asks as `notCall` does.

## Reproduction

A project of those two files and a third, `from pkg import run` and `run("A")`, under `calls(p).should().notCall("pkg.run")`.

## Root cause

`of_the_module` in `native/crates/eess-py-native/src/defined.rs` takes the longest module that is found for what the name is, and does not
ask whether the package over it binds the name to something else. Since task 93 the reading of names does (`Bound` in
`src/names/walk.rs`). The reference evaluator reads it as `defined.rs` does.

## Fix

Not designed. Where the package binds the name besides, the name is there. The words of a cause have the same fault: where a
package may bind the name of its module, "no folder holds `pkg.run`" is said though one does.

## Verification

- [ ] Red test written first
- [ ] The wide run's targets are the same but for those of this shape
