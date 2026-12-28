# Bug 1081: the `Fix:` of an import that turns on the roots names a remedy no option gives

## Status

- **State:** Draft. Reproduced on eess-py 1.0.0 as released (from PyPI, Python 3.13), on an invented project; the words read at the release's sources. No red test written.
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

Not built; the direction only. The remedy is said by what made each of the two folders a root, which the engine holds:

- a root the caller named (`script_dirs`): take it out of `script_dirs`;
- a root a run of pytest gives: the file it was derived from, and the project's own way to say what pytest collects
  (`testpaths`, or the file's name);
- a root the installation gives: names of their own.

Whether a rule file may itself leave a derived root out, or say which root comes first for which files, is a new
capability and not this bug: [proposal 038](../proposals/038-py-the-rule-file-says-which-folders-are-on-the-path-of-which-files.md).
Until one exists the `Fix:` names no such way.

## Verification

- [ ] Red test written first: the `Fix:` of the finding above names nothing that no option of `project()` gives, and names the file `jobs` was derived from; red today.
- [ ] The same for a root named in `script_dirs`, whose `Fix:` says to take it out of `script_dirs`.
- [ ] The recorded cases whose words move are re-recorded by their oracle, none by hand.

Deferred: none
