# Bug 0770: eess-py's random projects of names can make one that Python cannot run

## Status

- **State:** Draft
- **Severity:** Low. The CI step stops with a traceback and no verdict, about once in twenty runs of 80 projects. It is no false green: the step goes red. But a red that says nothing about the engine teaches people to run it again.
- **Origin:** self-found · the final gates of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 93: 1,600 projects of seed 718001
- **Reported:** 2026-12-18

## Symptom

`random_rules.py --projects 1600 --seed 718001` stops at project 1205 of `random_names.py` with `CalledProcessError`. The project raises
`AttributeError: module 'low' has no attribute 'get'` as Python runs it. `eess-py`'s own generator makes the same project, file for
file, so the fault is older than task 93.

## Reproduction

`random_names.write(base, "718001-1205")`, then run `runs/start.py`'s `main()`. In the project:

- `low.py` binds `environ` to `os.environ`.
- `mid.py` takes `*` of `low`, then `import low as environ`.
- `pack/inner.py` takes `*` of `low`, then `*` of `mid`, and calls `environ.get('A')`.

## Root cause

`Module.fresh` (`native/conformance/record/py/random_names.py`) may hand a module that rebinds names one it already holds. Here it
handed `mid` the name `environ`, and `mid` then bound it to the module `low`. What `mid` gives by `*` is still recorded as `os.environ`,
so `pack/inner.py` calls `get` on a module.

## Fix

Not designed. Either `fresh` gives no held name to an `import … as`, or `hold` records what the name now is, so that what a `*` of the
module gives follows it.

## Verification

- [ ] Red test written first: seed `718001-1205` made and run by Python
- [ ] 1,600 projects of seed 718001 run to a verdict
