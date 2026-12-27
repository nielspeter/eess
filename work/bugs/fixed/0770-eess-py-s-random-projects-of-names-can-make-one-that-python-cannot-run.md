# Bug 0770: eess-py's random projects of names can make one that Python cannot run

## Status

- **State:** Fixed — 2026-12-18, on the branch `eess-py-flakes`, with [bug 0762](./0762-the-random-projects-of-names-make-one-python-cannot-run.md), whose fault it is: what a `*` import of a made module gives follows a name it binds again to a module.
- **Severity:** Low. The CI step stops with a traceback and no verdict, about once in twenty runs of 80 projects. It is no false green: the step goes red. But a red that says nothing about the engine teaches people to run it again.
- **Origin:** self-found · the final gates of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 93: 1,600 projects of seed 718001
- **Reported:** 2026-12-18 · **Fixed:** 2026-12-18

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
handed `mid` the name `environ`, and `mid` then bound it to the module `low`. What `mid` gives by `*` was recorded without the names it
binds to a module, so after its `*` of `mid` the maker held `environ` in `pack/inner.py` as `os.environ` still, and wrote a call of
`get` on a module. [Bug 0762](./0762-the-random-projects-of-names-make-one-python-cannot-run.md) is the same fault.

## Fix

The second of the two the record named: what a `*` of the module gives follows what the name now is. `fresh` still hands a held name
to an `import … as`, so that the shape of a name bound again to a module is still made. Measured, and the report of a project Python
cannot run, in [bug 0762](./0762-the-random-projects-of-names-make-one-python-cannot-run.md).

## Verification

- [x] Red test written first: seed `718001-1205` made and run by Python raises on the maker as it was, and runs on the fixed one
- [x] done-otherwise: project 1205, made and run by Python, runs, and so does `named` on it; the 1,600 projects were not run, for heavy
      runs are CI's on this machine (the owner's decision of 2026-12-18). 107 runs of the step as CI runs it met no project the maker got wrong.

Deferred: none
