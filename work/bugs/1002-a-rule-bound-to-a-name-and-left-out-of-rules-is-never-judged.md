# Bug 1002: a rule bound to a name and left out of `RULES` is never judged, and nothing says so

## Status

- **State:** Draft
- **Severity:** Medium: a silent pass. `eess check` exits 0 over a rule its author wrote and thinks is judged. The run says how many rules it judged, and the README says that `RULES` is all that is read, so an author who counts sees it.
- **Origin:** the adopter's review of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 117, 2026-12-25. It is older than that task
- **Reported:** 2026-12-25

## Symptom

```python
# tools/eess/arch_rules.py
from eess_py import calls, modules, project, stdlib

p = project(".")
RULES = [modules(p).that().reside_in("app/**").should().not_import(stdlib()).rule(id="app/no-stdlib")]

exits = calls(p).should().not_call("sys.exit").rule(id="api/no-exit")
```

| how the second rule is left                            | `eess check` says                                                  |
| ------------------------------------------------------ | ------------------------------------------------------------------ |
| bound to a name of the module, as above                | **`1 rule across 1 file · 0 failing`, exit 0**, whatever it breaks |
| a statement of its own, with no name and no `.check()` | red: "this rule is never judged, so it can never fail"             |
| in a test function, a statement of its own             | red, the same words                                                |

The README of eess-py walked into it: its example of a rule of your own ended in `flags = (…)`, and pasted under the rule file of section 2 it was never judged. The example is an entry of `RULES` since task 117,
and a test runs it through `eess check`.

## Root cause

The guard reads the text of the statement a rule is made in (`packages/core/python/src/eess/_runtime.py`): a statement that keeps nothing is a rule that is left. One that binds a name keeps it, and may use it further down: in `RULES`,
in a function that returns the rules, or in another rule file that imports it. `eess check` reads `RULES` and looks at no other name of the module (`_rules`, `packages/core/python/src/eess/_cli.py`).

## What a fix has to settle

- `eess check` holds the module when it reads `RULES`, so it can see the rules its names hold and `RULES` does not. Which of those are meant: a rule another file imports, one a helper builds on, a chain with more
  to come. A name that starts with `_` says so already, for the guard.
- Whether it is a finding or a note beside the summary. A finding that is wrong on a helper module costs an author a rename; a note is what a green says and nobody has to read.
- pytest has no such moment: `rules_test(RULES)` is given the list and not the module.
