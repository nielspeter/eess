---
'@nielspeter/eess-binding': patch
'eess-py': patch
---

eess-py: `eess check` now says which folders the project's modules are imported from, and why each is one. A line under the summary names the first eight that every run of pytest shares and the first three that single runs add, each with its reason (the project's folder, a `src` layout its build backend installs, what a bare `pytest` would collect, pytest's `pythonpath`, a folder in `script_dirs`), and counts the rest; in `--format json` it is one of the `notes`. A folder nobody named can be a root, because a file in it has a name pytest collects, and nothing in the report said so before.

An import that is one file or another "by which root comes first" now names the two roots, each with its reason. Its `Fix:` is now "Give the modules names of their own" and no more. It no longer says to "leave the other folders out of the roots", which no option does, nor to judge one folder alone, which judges another project. What does undo a root, and when that is wrong, depends on how your code is run: "Which folders an import is looked up in" in `docs/python.md` says it, and the new line names that page.

Two other findings about the roots no longer say to set `project(root=…)` to one of the folders: of an import where too many roots hold modules of one name to try every order of them, and of a file that no order of the roots loads as the module it is. Done, it judged another project, and a run could pass with the violation still there. Each still says what is right: give the modules, or the package, names of their own.

The words of these findings and of their `Fix:` change, and every report has one more line. In `--format json` the new note stands before the notes of the single rules, so anything that reads `notes` by position finds those one place later. No verdict changes.
