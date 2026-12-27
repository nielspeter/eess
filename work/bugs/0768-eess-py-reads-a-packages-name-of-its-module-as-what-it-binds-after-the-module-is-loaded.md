# Bug 0768: eess-py reads a package's name of its module as what it binds, after the module is loaded

## Status

- **State:** Draft
- **Severity:** Low — a finding where a cause is right: 12 false findings in 3,700 calls of the architect's random packages, never a green.
- **Origin:** self-found · the architect's re-check of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 93 (N3)
- **Reported:** 2026-12-18

## Symptom

`p/__init__.py` says `from os import getenv as x`, and later `import p.x as g`; `m.py` says `import p.x as z`, then `z("A")`.
`notCall("os.getenv")` finds `z()` for certain. Python calls the module `p.x`: loading a submodule sets the package's attribute to it,
after whatever the `__init__` bound by that name.

## Reproduction

The two files above, under `calls(project()).should().notCall("os.getenv")`.

## Root cause

The walk reads what a package binds by the name of its own module as what the name is (`bound` in
`native/crates/eess-py-native/src/names/walk.rs`, the plan's "Decided" of task 93). Where the submodule is loaded too, it is either. The
imports already know it (`Takes::Either` in `named_from`, `native/crates/eess-py-native/src/modules.rs`): two owners of one question,
what a package's name is.

## Fix

Not designed. The architect's review of task 93 (question 3) recommends one function in `bindings.rs` that says what a package's name is
(its module, what it binds, either, served, none), asked by the imports, the names and the rule's own names; it would close this,
[bug 0765](./fixed/0765-eess-py-takes-a-module-whose-own-import-fails-for-one-a-star-import-takes.md) and
[bug 0766](./0766-eess-py-calls-a-name-dead-that-a-package-gives-the-name-of-its-module.md) together, before task 42.

## Verification

- [ ] Red test written first
- [ ] The architect's random packages: no finding where Python calls another thing
