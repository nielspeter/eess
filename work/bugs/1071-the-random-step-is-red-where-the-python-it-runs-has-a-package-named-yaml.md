# Bug 1071: the random step is red where the Python it runs has a package named `yaml`

## Status

- **State:** Draft. Measured on two engines; not fixed.
- **Severity:** Low: a comparison's own fixture, and no verdict of eess-py. CI's step is green, for the Python it runs has no
  such package; a developer who runs the step with the machine's own `python3` reads a red that no change caused.
- **Origin:** self-found, running CI's random step locally for
  [bug 0896](./fixed/0896-eess-py-parses-a-text-again-for-each-name-asked-of-it.md).
- **Reported:** 2026-12-28

## Symptom

`python3 -I native/conformance/record/py/random_rules.py python3 --seed 253804189 --refused 0`, CI's own line, with a
`python3` that has PyYAML in its own `dist-packages` (`/usr/lib/python3/dist-packages/yaml`, Python 3.14.4 here):

```
✗ random rules — 480 rules over 80 projects, … 19658 requests asked on a kept handle · 7 differ
  project 25 (roots ['proj/tests/a', 'proj/tests/b'], path ['site'], ignore []): 32 imports Python runs otherwise than the evaluator reads them:
proj/env/uses_0.py:3 `from yaml import *`, the roots ['proj/env', 'proj/.gen']: Python binds yaml.emitter
(`/usr/lib/python3/dist-packages/yaml/emitter.py`), and it is read as [{'module': 'yaml', 'places': [{… 'unread': 'site/yaml' …}], 'namespace': True, …}]
```

Seven projects of the eighty differ (25, 27, 28, 37, 52, 54 and 70), each only in imports of `yaml`, and the step ends 1.
Its other two comparisons, of names and of elements, are green in the same run.

Run on two engines with that same `python3`, 2026-12-28: `origin/eess-py-next` at dd5bfc77, before
[bug 0896](./fixed/0896-eess-py-parses-a-text-again-for-each-name-asked-of-it.md)'s commits (7 min 28 s), and the branch with
them (4 min). Both end 1 with "7 differ", and the lines they print are the same, line for line, but for the names of the
temporary folders. With a CPython that has no package of that name (uv's 3.12) the branch is green, in 4 min 13 s.

## Root cause

The step makes up projects whose installed package is named `yaml` (`TOPS`, and `site/yaml` in each project), and runs each
import with the Python it is given. The comparison that differs is of that Python against the reference evaluator, and
neither is the engine. Where the project's `site/yaml` is a folder with no `__init__`, or is not first on the path, the
Python's own `yaml` is the one imported, and the evaluator reads the project's.

## Fix

Not built. Either the step refuses a Python that can import one of the names it makes up, by name, before it makes a
project; or it runs each import with a path that holds nothing of the interpreter's own `site-packages` (`-S` beside `-I`,
where nothing else needs them).

## Verification

- [ ] The line above with the machine's own `python3` ends 0, or is refused naming the package.
