# Bug 0900: two rule files of one name in one pytest run: the first is judged twice, and the second never

## Status

- **State:** Draft
- **Severity:** Medium — a false green, on a layout the README's own file name leads to; it takes two rule folders, neither a package, and test
  files of two names.
- **Origin:** self-found · the adopter review of [bug 0891](./fixed/0891-a-terminal-not-called-of-a-rule-made-elsewhere-passes.md)'s form, its F4
- **Reported:** 2026-12-22
- **Scope:** eess-py in pytest. `eess check` loads each rule file as a module of its own, and is right.

## Symptom

`real/a/arch_rules.py` holds a rule that passes and `real/b/arch_rules.py` one that is violated; beside each stands a test file of
another name, `test_architecture = rules_test(RULES)`. Measured on 2026-12-22, Python 3.12, pytest 9.2.0:

| Run                           | Result                                                                                      |
| ----------------------------- | ------------------------------------------------------------------------------------------- |
| `pytest real/a real/b`        | `2 passed`: `test_a.py::test_architecture[a/one]` and `test_b.py::test_architecture[a/one]` |
| `pytest real/b`               | 1 failed                                                                                    |
| `eess check` of the two files | exit 1                                                                                      |

With test files of one name too, pytest stops ("import file mismatch"), and whoever renames only those gets the green. The test
written by hand does the same.

## Root cause

pytest puts each test folder on the path and Python imports a module once by its name, so `from arch_rules import RULES` in the
second test file gives the first folder's rules.

## Fix

Not designed. The README says to give each rule file a name of its own. `rules_test` sees the list it is given and the file that
calls it, and not where the list came from. It could ask whether the module the caller took `RULES` from stands where the
caller's own folder would give it; what that refuses among right programs (rules shared from another folder) is to be measured first.

## Verification

- [ ] Red test written first: the two folders in one run, the second folder's violation reported.
