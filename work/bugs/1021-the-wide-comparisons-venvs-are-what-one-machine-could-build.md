# Bug 1021: the wide comparison's venvs are what one machine could build

## Status

- **State:** Draft. Measured, not designed.
- **Severity:** Low. The defect is the wide comparison's (`native/conformance/record/py`), which no adopter runs, and it is no false pass: the engine and the evaluator are still compared over whatever each venv holds.
  Its cost is a comparison that is red on another machine for nothing the engine did, so `py-wide` cannot be a check a merge needs until it is closed.
- **Origin:** self-found · [spike 1020](../spikes/1020-what-py-wide-runs-and-when.md), the measurement before task 65 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)
- **Reported:** 2026-12-26

## Symptom

`wide_resolve.py venvs` makes a venv for each of 26 projects on each interpreter, and `wide-expected.json` holds counts of what those venvs hold: the projects whose venv is bare by name, the extras that did
not install by name, how many installed packages are judged as a project, and each rule's findings and causes over what a project can import.

Every other input of those counts is written down (the projects by commit, each lock, Django's by a date, uv, the interpreter). One is not: **a package with no wheel for the interpreter is built from its source,
and whether that build succeeds is the machine's**. On the machine the counts were recorded on, made again from nothing on 2026-12-26:

| what                                                                 | on this machine                                                                                      | what decides it                                                          |
| -------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------ |
| Django's extra `mysqlclient`, 3.12 and 3.15                          | does not install, and is held by name as not installed                                               | MySQL's client library and its headers, which this machine does not have |
| `cffi==2.0.0` on 3.15                                                | does not build (`ffi.h: No such file or directory`), so three projects' venvs are bare, held by name | libffi's headers, which this machine does not have                       |
| `zstandard==0.25.0` on 3.15                                          | builds, in 547 s, so two projects' venvs are whole                                                   | a C compiler, which this machine has                                     |
| `pydantic-core`, `jiter`, `tiktoken`, `ormsgpack`, `pyarrow` on 3.15 | do not build, so 16 projects' venvs are bare                                                         | not looked at: what each build needs of this machine                     |

A machine with libffi's headers, or with MySQL's, or without a compiler, makes other venvs, and the comparison is red there against the recorded counts with no difference between the engine and the evaluator.
Whether GitHub's runner is such a machine was not measured: only a run there says.

Two more, of the same root:

- **A cold `venvs` can stop on uv's lock.** Four venvs are made side by side, and each that needs `zstandard` waits for the one that builds it. uv gives up after 300 s (`UV_LOCK_TIMEOUT`); the build took 547 s, so
  `langchain/standard-tests` on 3.15 was `failed` and `venvs` ended 1. With the wait raised, the same step was green. The workflow `py-wide` raises it; a run by hand does not.
- **A bare venv's cause is whichever build failed first.** Two makings of the same 20 bare venvs named other packages for five of them (`langchain/partners/exa`: `jiter==0.11.0`, then
  `pydantic-core==2.41.4`). Only the names of the bare projects are held, so nothing is red by it; the cause printed is not a fact of the project.

## Root cause

`make_venv` (`wide_resolve.py`) runs `uv sync --frozen`, and `extras` runs `uv pip install`, with builds from source allowed. A lock pins each package's files, and a wheel is the same bytes on every machine;
a source build is a program run on this one.

## What would close it (not designed)

Make no venv by building: a package with no wheel for the interpreter is then missing on every machine alike, by the lock alone. uv says so in other words
(``can't be installed because it is marked as `--no-build` but has no binary distribution``), which `CANNOT_INSTALL` does not hold yet, and the project's own editable install is a build too, so it is the
packages of the lock that are not to be built, not the project. `uv pip install` did not refuse a build under `UV_NO_BUILD=1` when asked (uv 0.13.1), so the extras need the flag itself.
Every count is then recorded again: the venvs that built `zstandard` here become bare.

## Verification

Not fixed. When it is: `venvs` made twice from nothing, once with no C compiler on the `PATH`, give the same bare projects and the same extras, and `wide_resolve.py compare`, `wide.py compare` and
`wide_rules.py compare` are green on both; then the first green run of `py-wide` on a runner.
