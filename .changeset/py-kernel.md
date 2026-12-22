---
'@nielspeter/eess': none
'@nielspeter/eess-binding': none
'eess-py': none
---

eess's runtime for Python is a package of its own, `eess` (`packages/core/python`), which every dialect's Python builder
stands on (plan 0686, task 82). `eess-py` brings it, and reads as before; an error it raises is called `eess.ArchRuleError` in
a traceback, where it was `eess_py._refusals.ArchRuleError`.
