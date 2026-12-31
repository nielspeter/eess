# Bug 1290: a test of eess-py's writes a start-up line into the environment that the tests beside it read

## Status

- **State:** Draft. Seen in one run of the suite in six processes at once, and made again with such a line in the environment.
- **Severity:** Low. It is of the tests and not of eess-py. CI runs the suite in one process, where a test's file is gone before the next test begins.
- **Origin:** self-found · 2026-12-31, the last run of [bug 1214](./fixed/1214-py-the-members-of-another-packages-enumeration-are-asked-for-hints.md)'s branch
- **Reported:** 2026-12-31

## Symptom

`python -m pytest -q -n 6` in `packages/py`: 950 passed and 2 failed.

- `tests/test_terminals.py`, `test_a_name_is_asked_of_the_runs_whose_files_a_rule_selects`
- `tests/test_roots.py`, `test_what_only_the_outer_run_selects_in_a_nested_member_is_examined`

Each expects a finding that a name names nothing, or that only another run finds it. Each got "is not known" in its place. The message of the first quotes a line of a `.pth` file, and the folder in it is that of a test running beside: `test_a_folder_a_pth_file_names_made_while_the_interpreter_runs_is_read_again` in `tests/test_held_reads.py`.

Made again on purpose, with the two files run alone (55 tests):

| in the environment's `site-packages`       | failed       |
| ------------------------------------------ | ------------ |
| nothing more                               | 0            |
| a `.pth` file with a line that runs code   | the same two |
| a `.pth` file with a line that is a folder | 0            |

## Cause

The test writes two `.pth` files into `site.getsitepackages()[0]`, which is the environment that the whole suite runs in. One of them holds a line that runs code. eess-py says of every rule judged in that environment that such a line may serve a module, and it is right to (clause 3 of [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)).

The line acts in the interpreters of its own test alone, but it is there for all to read.

Three other tests of the same file write there too: two a `.pth` file that names a folder, and one a `sitecustomize.py`. No failure was seen from any of them.

## What would mend it

An environment of its own, as `tests/test_rests.py` makes one for its start-up line. There the rule is judged in a process that the test starts. Here a held `Project` is judged twice in the running process, so the test has to move into a script that the other environment runs. That is more than the one line.
