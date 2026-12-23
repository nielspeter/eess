---
'@nielspeter/eess-binding': none
---

eess-py: an import rule no longer looks at every read of a module for each of its imports (bug 0876). On Django a rule after
the first takes 1.5 s of CPU where it took 18, and the first 9.5 s where it took 44; the findings are the same.
