---
'@nielspeter/eess-binding': patch
'eess-py': patch
---

eess-py: `eess check` now says which folders the project's modules are imported from, and why each is one. A line under the summary names every root with its reason (the project's folder, a `src` layout its build backend installs, what a bare `pytest` would collect, pytest's `pythonpath`, a folder in `script_dirs`), in `--format json` as one of the `notes`. A folder nobody named can be a root, because a file in it has a name pytest collects, and nothing in the report said so before.

An import that is one file or another "by which root comes first" now names the two roots, each with its reason. Its `Fix:` no longer says to "leave the other folders out of the roots", which no option does. It says what makes the folder no root where it came from: `testpaths` in pytest's configuration (or another name for the file pytest collects), `pythonpath`, or `script_dirs`.

The words of that finding and of its `Fix:` change, and every report has one more line and one more note. No verdict changes.
