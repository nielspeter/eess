---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
'eess-py': minor
'@nielspeter/eess-crossvalidate': none
---

**The run right after an edit costs what any run costs** (bug 1085). A file's time is not trusted until it is two seconds old, so until then each rule read the whole project again. Now eess compares what the changed files hold with what it read, and reads the project once.

| right after one file changed        | before | now   | at rest |
| ----------------------------------- | ------ | ----- | ------- |
| eess-py, 14 rules over 200 modules  | 2.3 s  | 0.4 s | 0.4 s   |
| eess-py, 2 rules over 3,000 modules | 5.6 s  | 3.2 s | 3.1 s   |
| eess-ts, 14 rules over 200 modules  | 0.6 s  | 0.2 s | 0.2 s   |

That is the run a coding agent makes after each edit, and the one a CI job makes after a checkout. A second change to a file within its clock's grain is still seen, by what the file holds.

No rule's answer changes, and there is nothing to do.
