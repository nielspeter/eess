# Bug 0974: a module that another puts in `sys.modules` as its own is read as nothing

## Status

- **State:** Rejected — 2026-12-25, out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25): a module put into `sys.modules` under another name is registered as the code runs. To a rule, an import by that name (`requests.packages.urllib3`, in 4 of the 314 projects) names what no file holds, and is not known, a cause, whether `requests` is installed or not (measured by the review of the pull request: `from requests.packages import urllib3` is "binds no `urllib3` that can be read", `import requests.packages.urllib3` is "neither a module of the project nor installed"); it is never the finding of what it stands for, and never a pass. `docs/python.md` ("What eess-py judges") names the form with this example's shape.
- **Severity:** High: a false green, of a form that a much used package has. `requests` gives `urllib3` as `requests.packages.urllib3`, and 4 of 314 public projects import it by that name.
- **Origin:** self-found · measuring the second review of [bug 0854](../fixed/0854-a-name-a-star-gives-only-where-a-package-s-own-module-is-there-is-read-as-given.md)
- **Reported:** 2026-12-23

## Symptom

```python
# site-packages/registers.py
import sys
import json

sys.modules[__name__ + ".sub"] = json

# src/app.py
import registers.sub as sub     # json, on Python 3.12 to 3.15
```

`not_import(modules_named("json"))` over `app.py` passes. So does the form of `requests/packages.py`, which sets `sys.modules[f"requests.packages.{mod}"]` for each module of `urllib3`:
`from requests.packages.urllib3.util import retry` passes `not_import(modules_named("urllib3"))`, and Python takes `urllib3/util.py`.

Asked of the engine and of Python 3.12 to 3.15 in an environment with no other finder:

| what puts it there                           | `not_import(modules_named(…))` | Python takes it |
| -------------------------------------------- | ------------------------------ | --------------- |
| the installed module itself, or a package    | **green**                      | yes             |
| a module under a root beside the project     | **green**                      | yes             |
| a helper that the module calls with its name | **green**                      | yes             |
| another installed module, imported before    | **green**                      | yes             |
| a module of the project itself               | finding, not known             | yes             |
| nothing                                      | green                          | no, it raises   |

Beside another finder each is a finding, for the finder may serve it. A rule that allows only some modules, or that names files, says "not known" of each.

## Root cause

`lacks` and `nowhere` (`native/crates/eess-py-native/src/modules.rs`) call a name that no folder holds `missing`, and `Modules::settles` then says of a missing name that it is certainly none of
the modules a rule names, where its first part is nothing of the project's. That is right of a module that is not installed. Of a name under a module that **is** found, Python looks in
`sys.modules` first, and what runs before may have put any module there. The reference evaluator says the same as the engine; its run by Python is red on such an import in a fixture.

## What a fix has to settle

A name under a module that is found, and that no folder holds, would be not known, whoever may have put it there. Count first how many imports of the public projects that makes a finding of
a rule that names modules: each `from m import x` where `m` has no `x` that can be read is one too.

## Verification

- [x] dropped-on-purpose — a module registered under another name at run time is not followed (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): Red test written first, by Python: each row above, as a case
