# Bug 0744: eess-py says why a target is dead by one order of the roots

## Status

- **State:** Draft — reproduced by a random project; the verdict is right, its reason is not the whole one.
- **Severity:** Low — the finding is made, and blocks, as it must. Its words say that no folder holds the
  module, where one does and holds no Python.
- **Origin:** self-found · the random projects of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s tasks 38 and 39
- **Reported:** 2026-12-16

## Symptom

`modulesNamed('app.db')` is dead: one root holds `app` without a `db`, and another holds `app/db`, a folder
with no Python in it. eess-py says `no root and no folder of the environment's path holds app.db`. The
reference evaluator says ``the folder `…/app/db` holds no Python``, which tells the reader what to look at.

## Reproduction

```bash
python3.12 native/conformance/record/py/random_rules.py python3.12 --seed 383900 --number 1546
```

Three roots: `libs` (`app/__init__.py`, and `app/db.pyi`), `env`, and `.gen` (`app/__init__.py`, and `app/db/`
with a `.pyi` alone). Given with `.gen` first, the two say the same.

## Root cause

`fault` in `native/crates/eess-py-native/src/imports.rs` asks `empty_of(name, Order::default())`: the order
the roots are given in, and no other. Whether the module is found at all is asked under every order.

## Fix

Ask `empty_of` under each order of `orders_deciding(name)`, and say the first folder found.

## Verification

- [ ] Red test written first: a rule of the set `identity` over such roots, and its hand-written verdict.
- [ ] The random project above differs in nothing.

Deferred: none
