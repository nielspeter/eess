# Bug 1081: the `Fix:` of an import that turns on the roots names a remedy no option gives

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-py-roots-are-said`, with [bug 1080](./1080-eess-check-never-names-the-roots-eess-py-derived-nor-why.md): the `Fix:` is "Give the modules names of their own", with the page that says what undoes a root and when that is wrong. Reproduced first on eess-py 1.0.0 as released (from PyPI, Python 3.13), on an invented project.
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

`turns_on_the_roots` (`native/crates/eess-py-native/src/imports.rs`) says what eess-py knows: the files the import may be,
the roots they lie under, and why each is one. What to do is what is right however the code is run: "give the modules names
of their own". "Leave the other folders that hold one out of the roots" is said nowhere; nor is "set project(root=…) to a
folder that holds one", which judges another project, as the Symptom above says. The two tried remedies of those names in the
recorded set `remedies` are taken out with the words.

What cleared the finding here, `testpaths`, is not said by it. Three writings of this fix said how to undo a root, each on a
condition, and the reviews of the pull request found each unsafe in some layout, done as it was written:

1. To give the files of a root names that pytest does not collect: said of the project's own tests, it would have silenced
   them.
2. To take a folder out of `script_dirs` or `pythonpath`: a hidden folder is then no longer read, and a violation in it was a
   green ([bug 1127](./1127-the-fix-that-takes-a-hidden-folder-out-of-the-roots-stops-it-from-being-judged.md)).
3. To name the tests' folders in `testpaths`, "where `jobs/load_test.py` is no test": a script is no test, and
   `python jobs/load_test.py` puts `jobs` first on the path whatever pytest collects. With `from catalog import connect` in
   it, and `from sqlite3 import connect` in `jobs/catalog.py`, the run went from exit 1 to exit 0, and the script still
   opened the connection.

Whether it is right to undo a root depends on how the code is run, which no file says and eess-py does not know. So it is said
where it can be said with its "when not to": a table in "Which folders an import is looked up in" in `docs/python.md` has why
a folder is a root, what undoes it, and when that is wrong, and the `Fix:` names that page. A run without such a finding names none. The reasons are the
host's words, as before (`packages/py/src/eess_py/_roots.py`); a folder that is a root for two reasons says both.

On the reproduction, with a wheel of this branch:

```
  Fix: Give the modules names of their own. https://github.com/NielsPeter/eess/blob/main/docs/python.md#which-folders-an-import-is-looked-up-in says what undoes a root, and when not to. No waiver applies to this.
```

The page stands in the words of the `Fix:`: a cause's `docs` is the link the rule's author gives, and the kernel has no other
place for one.

The same words about a folder that holds no Python are another path, in a file this fix stayed out of:
[bug 1093](../1093-the-fix-of-an-import-of-a-folder-that-holds-no-python-says-to-leave-it-out-of-the-roots.md). Two other
messages said to set `project(root=…)`, and say it no more:
[bug 1138](./1138-two-findings-about-the-roots-still-say-to-set-the-project-to-one-folder.md). Whether a rule file may
itself leave a derived root out is
[proposal 038](../../proposals/038-py-the-rule-file-says-which-folders-are-on-the-path-of-which-files.md).

## Verification

- [x] Red test written first, through `eess check`: `packages/py/tests/test_roots_said.py`. The `Fix:` of the finding above names neither "out of the roots" nor `project(root=`; red on eess-py 1.0.0 as released.
- [x] What the `Fix:` says to do is done there, and the finding is gone: `test_what_the_finding_says_to_do_clears_it_and_a_green_says_its_roots_too`.
- [x] No finding says how to undo a root, in the four layouts where it was wrong: `test_a_finding_says_why_a_folder_is_a_root_and_never_how_to_undo_it` (the script that is run, a hidden folder in `script_dirs` and on `pythonpath`, a folder that is a root for two reasons). The first and the last are red on a wheel of the third writing. What the `Fix:` does say, done, clears the finding and leaves the violation in the folder found.
- [x] The engine alone: `an_import_that_turns_on_the_roots_names_them_and_says_to_undo_none` in `native/crates/eess-py-native/tests/rests.rs`, and the rows of the sabotage matrix named "roots said: …", each red, one of them that a finding says to undo a root.
- [x] The page's example is run by `native/ci/docs_python.py`, `testpaths` in a project where it is right among it.
- [x] The recorded cases whose words move are re-recorded by their oracle, none by hand: the evaluator (`native/conformance/record/py/rules.py`) on CPython 3.12 to 3.15; `cycles`, `identity`, `remedies` and `workspace` moved, in a finding's `message` and `suggestion` alone; the page's link then moved 276 of their suggestions and nothing else.

Deferred: none
