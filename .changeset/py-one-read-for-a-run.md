---
'eess-py': patch
---

One `eess check` reads a project once, however many rule files name it (bug 1083). Each rule file's `project()` made a
handle of its own, so two rule files cost twice one, and a helper module that held the one `p` did not help. Within a run
every project is now judged on the run's one handle, which keeps a read by the folder, `script_dirs`, `ignore`, the roots
and the runs it was made with: rule files that name the same project share its read, and projects that are read otherwise
do not. Nothing is kept after the run. Within two seconds of a change to the project each rule still reads it again, as
before. `clear()` of one project in a run forgets the read of every project of that run.
