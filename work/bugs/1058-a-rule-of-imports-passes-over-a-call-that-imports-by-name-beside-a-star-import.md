# Bug 1058: a rule of imports passes over a call that imports by name beside a `*` import that is not read through

## Status

- **State:** Draft. A known limit, stated in `docs/python.md`; not built.
- **Severity:** A false pass on source as written, met nowhere in the corpus, and not owed before the release (the owner, 2026-12-27). `not_import("os")` is green over `__import__("os")`, with no finding and no cause. Over the 314 projects, counted by the second look at pull request #473 with `ast`: 50 places in 5 projects have the ingredients (the bare function, no import statement binding it, a `*` import in the file), and in each the `*` import is of a module of the project that is read through, so none is this form.
- **Origin:** self-found · the answer to the review of pull request #473 (its B2), where the same doubt was built for `not_call` and `not_read` ([bug 1012](fixed/1012-a-call-that-imports-by-name-used-in-its-own-expression-passes.md))
- **Reported:** 2026-12-27
- **Scope:** eess-py: `not_import`, `only_import` and the cycles, for a call of `__import__` or `import_module` by its bare name in a file with a `*` import of a module that eess-py does not read through.

## Symptom

```python
from ghost_xyz import *   # not installed; `from json import *` answers the same

__import__("os")
```

`modules(p).should().not_import(modules_named("os"))` passes: examined 1, no finding, no cause. Without the `*` import the
call is the finding "`__import__("os")` imports `os`, which the rule forbids". Beside a `*` import of a module of the
project that is read and binds no `__import__` it is the finding too.

In the same file `calls(p).should().not_call("open")` says of `open("f")` that "a `*` import may bind `open`", and since the
answer to that review `not_call("os.getenv")` says the same of `__import__("os").getenv()`.

## Root cause

`imports::importing` (`native/crates/eess-py-native/src/imports.rs`) keeps a call only where the function is one that
imports by name for certain (`Names::Yes`). Where a `*` import may bind the name, the answer is "not known, and why"
(`Names::Open`), and the call is dropped with the reads that hand such a function on. `by_name` in the reference
evaluator (`native/conformance/record/py/rules.py`) drops it alike, so the recorded sets agree.

## Fix (not built)

Where the answer is `Names::Open` and the call writes a module's name, say that what it imports is not known, with the
reason the names walk gives: one cause for each such call, as for a call that writes the name and not the rest
(`Importing::not_known`). `imports::held_import` already reads that answer for the names; the two should read it once.

## Verification

- [ ] When fixed: red first through `.check()`; a recorded rule in the `imports` set for a `*` import of the standard library's, of a module that is not installed, and of a module of the project that is read (the finding); a sabotage row.
