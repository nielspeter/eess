# Bug 0883: a `__package__` that another module sets on a module is not read

## Status

- **State:** Rejected — 2026-12-26, out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25): a `__package__` that another module's code sets on a module is a change made as the code runs, by the same words as [bug 0967](./0967-a-package-that-another-modules-code-sets-is-not-seen.md). It is silent before and after the amendment.
- **Severity:** Low. A false green, of a form that nothing met uses on a module of the project: `x.__package__ = …` is written 10 times in 102,414 modules of 314 projects, by
  their lines on a module that is made on the spot or on no module at all.
- **Origin:** self-found · beside the measurements of [bug 0933](../fixed/0933-every-relative-import-of-a-module-that-sets-attributes-by-a-computed-name-is-not-known.md)
- **Reported:** 2026-12-23

## Symptom

```python
# pkg/m.py
import setter
from .util import WHO
# setter.py
from pkg import m
m.__package__ = "other"
```

Python, on 3.12 to 3.15, takes `other/util.py`, not `pkg/util.py`. eess-py reads the import as `pkg.util`, so a rule that allows only that passes. The same where
`setter` hands `m` to a function that sets it, `setattr(on, name, value)`.

## Root cause

`sets_own_package` (`native/crates/eess-py-native/src/bindings.rs`) asks what the module's own code does. The first form is a store with the name written out on what is that module for certain, which
[bug 0850](../fixed/0850-a-package-s-own-name-set-by-its-globals-or-an-importer-is-read-as-its-submodule.md)'s `stores` hold already, and `settings("__package__")` may answer. The
second is a name set on a module that is handed on, which [bug 0853](../0853-a-module-handed-on-as-a-value-gains-a-name-unseen.md) records.

## Verification

- [x] dropped-on-purpose — code that changes itself as it runs is not judged (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): Red test written first: the first form, a cause
