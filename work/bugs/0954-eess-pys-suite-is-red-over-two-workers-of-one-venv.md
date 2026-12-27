# Bug 0954: eess-py's suite is red over two workers of one venv

## Status

- **State:** Draft
- **Severity:** Low — a test suite that must run in one process, as CI runs it. No verdict of a user's is in it.
- **Origin:** self-found · a run of task 82's in [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)
- **Reported:** 2026-12-23

## Symptom

`pytest -n 4` over `packages/py/tests`, in one venv: 2 failed, 344 passed. In one process: 346 passed. The two were
`test_what_a_finding_names_is_written_as_the_rule_is[a-target-that-names-nothing]` in `test_words.py`, whose finding said that "what a `.pth` line runs" was not known, and
`test_a_folder_a_pth_file_names_made_while_the_interpreter_runs_is_read_again` in `test_held_reads.py`. Two suites started side by side in one venv do the same.

## Root cause

Three tests of `packages/py/tests/test_held_reads.py` write a `.pth` file into `site.getsitepackages()[0]`, the venv's own folder, for that folder is what they are about: the
interpreter reads `.pth` files nowhere else once it is isolated (`python -I`). Every other test that reads the environment meanwhile, in another process, reads that file too.

## Fix

Not built. The three need an interpreter of their own: a venv made for the test, with eess on its path, and the rule judged in a process of it. Until then the suite is run without `-n`.

## Verification

- [ ] `pytest -n 4` over `packages/py/tests` is green, three times.
