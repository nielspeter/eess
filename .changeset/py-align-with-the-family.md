---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py does three things as the rest of the family does them. Its rules are read from the process's
working directory: `project("pkg")` is the folder `pkg` there, where it judged `pkg/pkg/` or was refused
(bug 0787). A finding names its file by its absolute path, as eess-ts's and eess-md's do, so the kernel's
diff filter keeps it; the report prints the path from the working directory as before (bug 0788). An
`.excluding()` that waives nothing is the kernel's notice and no finding, as in every dialect (bug 0789);
a Python terminal warns it, and `.warn()`'s report, as an `ArchWarning`, which pytest shows beside a
passing test.
Nothing eess's Node packages ask of the library changes, and nothing is published.
