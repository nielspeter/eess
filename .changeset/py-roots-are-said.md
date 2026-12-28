---
'@nielspeter/eess-binding': patch
'eess-py': patch
---

eess-py: `eess check` now says which folders the project's modules are imported from, and why each is one. A line under the summary names every root with its reason (the project's folder, a `src` layout its build backend installs, what a bare `pytest` would collect, pytest's `pythonpath`, a folder in `script_dirs`), in `--format json` as one of the `notes`. A folder nobody named can be a root, because a file in it has a name pytest collects, and nothing in the report said so before.

An import that is one file or another "by which root comes first" now names the two roots, each with its reason. Its `Fix:` no longer says to "leave the other folders out of the roots", which no option does, nor to judge one folder alone, which judges another project. It says to give the modules names of their own, and, where eess-py knows of something that makes the folder no root without silencing a test, that too: `testpaths` in pytest's configuration or another name for a file pytest would collect that is no test, `pythonpath`, or `script_dirs`. It says none of these of a folder that `testpaths` names or that a `conftest.py` puts on the path, nor of a hidden folder that is read only because it is named: taken out, no rule would judge its files.

The words of that finding and of its `Fix:` change, and every report has one more line. In `--format json` the new note stands before the notes of the single rules, so anything that reads `notes` by position finds those one place later. No verdict changes.
