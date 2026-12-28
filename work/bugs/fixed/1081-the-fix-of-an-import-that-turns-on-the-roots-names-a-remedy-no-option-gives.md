# Bug 1081: the `Fix:` of an import that turns on the roots names a remedy no option gives

## Status

- **State:** Fixed — 2026-12-28, on `fix-eess-py-roots-are-said`, with [bug 1080](./1080-eess-check-never-names-the-roots-eess-py-derived-nor-why.md): the `Fix:` says what makes a folder no root where the host knows of something that does, in the host's words, and never that a root can be left out otherwise. Reproduced first on eess-py 1.0.0 as released (from PyPI, Python 3.13), on an invented project.
- **Severity:** Low. Words only: the finding is right, red and unsuppressable. Its `Fix:` line sends the author to look for an option that is not there, and leaves out the one thing that cleared the finding.
- **Origin:** inbound · the trial of eess-py 1.0.0 on a second Python adopter, 2026-12-28; verified here on an invented project
- **Reported:** 2026-12-28

## Symptom

The project of [bug 1080](./1080-eess-check-never-names-the-roots-eess-py-derived-nor-why.md): a folder `jobs` that
eess-py derived as a root, because a script in it has a name pytest would collect, holds a script `jobs/catalog.py`
beside the package `catalog`.

```
  what `from catalog import titles` imports is not known: it is `catalog/titles.py` or `jobs/catalog.py` (which binds no `titles`), by which root comes first
  tests/test_titles.py:1 — test_titles
  Fix: Give the modules names of their own, or judge the files of one root at a time: leave the other folders that hold one out of the roots, or set project(root=…) to a folder that holds one. No waiver applies to this.
```

"Leave the other folders that hold one out of the roots": the author gave no roots, and nothing in a rule file takes one
away.

- `project()` takes a folder, `script_dirs`, `ignore` and `runs` (`packages/py/src/eess_py/_builder.py:552`).
  `script_dirs` adds a root. None removes one.
- `project(".", ignore=["jobs/catalog.py"])` was tried, as the nearest thing: the summary says
  `left out jobs/catalog.py (the project's ignore, 1 Python file)` and both findings stand, word for word. That is
  right (the file is still on the disk, and Python would still find it), and it is not what the `Fix:` led the author to
  expect.
- `project(root=…)` to a folder that holds one of the two judges another project: the rule was about `tests/**`.

What cleared it is not among the three: `[tool.pytest.ini_options] testpaths = ["tests"]` in `pyproject.toml`, after
which `jobs` is no root. The `Fix:` cannot say that today, for it does not know why a folder is a root: the reason is
not where the words are written.

## Reproduction

The commands of [bug 1080](./1080-eess-check-never-names-the-roots-eess-py-derived-nor-why.md), then the same with
`project(".", ignore=["jobs/catalog.py"])`: the two findings and their `Fix:` lines are unchanged.

## Root cause

`turns_on_the_roots` (`native/crates/eess-py-native/src/imports.rs:1036`) writes one remedy for every import that turns
on the order of the roots (`native/crates/eess-py-native/src/imports.rs:1050`), whoever made the folder a root: the
project's installation, a run of pytest, or the caller's `script_dirs`. Only the last is the author's to leave out. The
function is given the readings and the modules; a root's reason (`Root`, `native/crates/eess-py-native/src/resolve.rs:68`)
is not asked. The cycles say the same words through the same function
(`native/crates/eess-py-native/src/cycles.rs:386`).

## Fix

The engine reads no configuration ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)
clause 2), so it cannot say what a root was derived from but in words it is given. A root of a request may therefore
carry, beside its reason, a `remedy` (`eess-py-root`, `native/conformance/eess-plan-1.schema.json`): what the author does
so that the folder is no root, in the host's words. The host says one only where it derived the root from what the
author can say otherwise and doing it stops no test from being collected (`packages/py/src/eess_py/_roots.py`); the
review of the pull request found the first writing of this offered more, and would have told an author to give the tests
other names. Of a folder that the walk reads only because it is named, a hidden one, the engine says no remedy, for doing
it would leave the folder's files unread
([bug 1127](./1127-the-fix-that-takes-a-hidden-folder-out-of-the-roots-stops-it-from-being-judged.md)). What is said:

- a root pytest's prepend (or append) rule gives, for a file that is no `conftest.py`, where `testpaths` is not set:
  "where `jobs/load_test.py` is no test, name the folders pytest does collect from in `testpaths`", with the file pytest
  would read it from (the configuration the run has; `[tool.pytest.ini_options]` in the run's `pyproject.toml` where it
  has none), "or give it a name pytest does not collect". Where several files put the folder on the path, they are
  counted. `testpaths` is not named where pytest would not read it: of a run whose configuration lies above its folder;
- **none** for a folder that a `conftest.py` puts on the path (it says the folder is pytest's, and one above where
  collecting starts is loaded whatever `testpaths` says), and none where `testpaths` is set: every file is then one the
  project says pytest collects;
- a root on pytest's `pythonpath`: "take it out of `pythonpath` in `pytest.ini`, where no test imports from it";
- a root the caller named: "take it out of `script_dirs`, where no script is run from it";
- none for what installing the project gives.

A folder that is a root for two reasons says both, and what undoes each ("…, and also …"), for undoing one leaves it a
root by the other; where one of the two has nothing that undoes it, nothing is said to.

`turns_on_the_roots` (`native/crates/eess-py-native/src/imports.rs`) says "give the modules names of their own", and,
for each of the roots the import turns on that has a remedy, "or for `jobs` to be no root, " and the remedy. Where
neither root has one it says no more. "Leave the other folders that hold one out of the roots" is said nowhere; nor is
"set project(root=…) to a folder that holds one", which judges another project, as the Symptom above says. The two tried
remedies of those names in the recorded set `remedies` are taken out with the words.

On the reproduction, with a wheel of this branch:

```
  Fix: Give the modules names of their own, or for `jobs` to be no root, where `jobs/load_test.py` is no test, name the folders pytest does collect from in `testpaths` (`[tool.pytest.ini_options]` in `pyproject.toml`), or give it a name pytest does not collect. No waiver applies to this.
```

The same words about a folder that holds no Python are another path, in a file this fix stayed out of:
[bug 1093](../1093-the-fix-of-an-import-of-a-folder-that-holds-no-python-says-to-leave-it-out-of-the-roots.md).
Whether a rule file may itself leave a derived root out is
[proposal 038](../../proposals/038-py-the-rule-file-says-which-folders-are-on-the-path-of-which-files.md).

## Verification

- [x] Red test written first, through `eess check`: `packages/py/tests/test_roots_said.py`. The `Fix:` of the finding above names `testpaths` and `jobs/load_test.py`, and neither "out of the roots" nor `project(root=`; red on eess-py 1.0.0 as released.
- [x] Each thing a `Fix:` says to do is done there, and the finding is gone: `testpaths` in `pyproject.toml` and in a `pytest.ini` that pytest already reads, another name for the file (and for each of two), a name of its own for the module, the folder taken out of `pythonpath`, and out of `script_dirs`.
- [x] The same for a root named in `script_dirs`, whose `Fix:` says to take it out of `script_dirs`: `test_a_folder_the_caller_named_is_taken_out_where_it_was_named`; and for a folder that is a root twice, where one of the two done leaves the finding and both clear it: `test_a_folder_that_is_a_root_twice_says_what_undoes_each`.
- [x] Nothing is said that would silence a test: a `src` layout with a `conftest.py` in the project folder, `tests` with a `conftest.py` and two tests, and `testpaths` naming `tests` gives no root a remedy, and the `Fix:` of an import that turns on `tests` is "Give the modules names of their own" and no more, which done clears it (`test_nothing_is_said_to_do_that_would_silence_the_tests`, `test_a_conftest_is_never_said_to_be_given_another_name`). On the first writing of this fix the host said of `tests` there to give its three files names pytest does not collect.
- [x] The engine alone: `an_import_that_turns_on_the_roots_names_them_and_what_makes_one_no_root` in `native/crates/eess-py-native/tests/rests.rs` (a root with a remedy, one without, a `; ` in the host's words, a remedy that is no text), and the rows of the sabotage matrix named "roots said: …", each red.
- [x] The recorded cases whose words move are re-recorded by their oracle, none by hand: the evaluator (`native/conformance/record/py/rules.py`) on CPython 3.12 to 3.15; `cycles`, `identity`, `remedies` and `workspace` moved, in a finding's `message` and `suggestion` alone.

Deferred: none
