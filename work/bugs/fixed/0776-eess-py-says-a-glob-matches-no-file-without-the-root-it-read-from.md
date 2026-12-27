# Bug 0776: eess-py says a glob matches no file without naming the root it read from

## Status

- **State:** Fixed — 2026-12-22, on the branch `eess-py-report`: each run, green or red, says beside its verdict the
  absolute path of the folder it read, how many Python files that holds and what the walk left out.
- **Severity:** Low. The run is red, rightly; but the most likely first mistake, judging from another folder than
  the project's, is not named, so the author looks for the fault in the rule.
- **Origin:** review · the product review of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s
  tasks 75 and 81 (its record R6), reproduced with the generated builder
- **Reported:** 2026-12-18 · **Fixed:** 2026-12-22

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

## Root cause

The message named the glob and never the folder it was matched under. The engine has the request's `cwd` and the
project's root when it writes the finding.

## Fix

What a verdict rests on is said beside it ([task 42](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)):
"read 1 Python file under `/…/proj/tools`", after the summary of `eess check` in every format, after the report of a
`.check()` that fails, and in `.violations().notes`. It is not in the finding's message: the folder is one fact of the
run and not of each finding, and a message with a machine's path in it matches no baseline written on another. A source
that loaded nothing says in its message what the walk left out besides.

## Verification

- [x] The reproduction, run from `proj/tools`, names that folder: `packages/py/tests/test_rests.py`,
      `test_run_from_another_folder_than_the_projects_it_names_the_folder_it_read`.
