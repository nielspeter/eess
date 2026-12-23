# Bug 0776: eess-py says a glob matches no file without naming the root it read from

## Status

- **State:** Draft
- **Severity:** Low. The run is red, rightly; but the most likely first mistake, judging from another folder than
  the project's, is not named, so the author looks for the fault in the rule.
- **Origin:** review · the product review of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s
  tasks 75 and 81 (its record R6), reproduced with the generated builder
- **Reported:** 2026-12-18

## Symptom

`project()` resolves against the folder the rules run in. Run from `tools/` instead of the project's folder, every
rule says that its glob matches no file, or that its source loaded zero units, and neither message names the
folder it took as the project.

## Reproduction

A folder `proj` with `app/main.py` and an empty `tools/`; from `proj/tools`, with `eess-py` and `eess-binding`
installed:

```python
import json, eess_binding
from eess_py import project, modules, stdlib

rule = modules(project()).that().reside_in("app/**").should().not_import(stdlib())
said = json.loads(eess_binding.parse(eess_binding.judge(json.dumps(rule.request())))["stdout"])
print(said["findings"][0]["message"])  # "this rule's source loaded zero units …", no folder named
```

Seen again on 2026-12-22, by the adopter review of `rules_test`: run from `tools/eess`, as an editor that starts a test in its own folder
does, every rule fails with "no file under the project's root has such a path: a segment is misspelt, or names what is not there". The
glob is right and the folder is wrong. What works today, and the README says: `project(str(Path(__file__).parents[2]))`.

## Root cause

Not looked into. The engine has the request's `cwd` and the project's root when it writes the finding; the message
names neither.

## Fix

Not designed: the message names the project's folder as the engine resolved it.

## Verification

- [ ] The reproduction's message names `proj/tools` as the folder the rule read
