# Bug 0775: eess-py reads no import in a conftest's `pytest_plugins`

## Status

- **State:** Draft
- **Severity:** Medium. A forbidden import passes as green: pytest imports each module a `conftest.py` names in
  `pytest_plugins`, and eess-py sees no import there. Tests are judged from tasks 50 and 51 on, so this lies on the
  path of real rules.
- **Origin:** review · the enforcement review of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s
  tasks 50 and 51 (its record R1), reproduced with the generated builder of task 81
- **Reported:** 2026-12-18

## Symptom

`b/tests/conftest.py` says `pytest_plugins = ["a.fixtures"]`, which makes pytest import `a.fixtures`. The rule
`modules(project()).that().reside_in("b/**").should().not_import(files("a/**"))` examines 2 modules and finds
nothing. Write `import a.fixtures` in the same file and the rule is red.

## Reproduction

A project folder with `a/__init__.py`, `a/fixtures.py` (`VALUE = 1`), `b/tests/conftest.py`
(`pytest_plugins = ["a.fixtures"]`) and `b/tests/test_b.py`, nothing installing it. The script runs in that folder,
with `eess-py` and `eess-binding` installed:

```python
import json, eess_binding
from eess_py import project, modules, files

rule = modules(project()).that().reside_in("b/**").should().not_import(files("a/**"))
said = json.loads(eess_binding.parse(eess_binding.judge(json.dumps(rule.request())))["stdout"])
print(said["examined"], said["findings"])  # 2 [], where pytest imports a.fixtures
```

## Root cause

The facts read an import from import statements, and from `import_module` or `__import__` given one literal
([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 3's proposed amendment). A `pytest_plugins` list in a `conftest.py`, or in the module pytest runs
from, is a list of module names that pytest imports. It is neither, so nothing reads it.

## Fix

Not designed. It belongs beside task 39's literal `import_module`: a module-level `pytest_plugins` of literal
names in a `conftest.py` is an import of each of them. Any other form (a computed list, an entry point's plugin) is
a cause, never silence.

## Verification

- [ ] The reproduction above is red, naming `a.fixtures` and the `pytest_plugins` line
- [ ] A `pytest_plugins` the engine cannot read as literals is a cause
