---
'eess-py': none
---

eess-py's rules are read, as every host of the family reads its rules, from the process's working
directory: `project("pkg")` is the folder `pkg` there, where it judged `pkg/pkg/` or was refused
(bug 0787). Nothing is published.
