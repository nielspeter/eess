---
'@nielspeter/eess': none
'@nielspeter/eess-binding': none
'eess-py': none
---

eess's half for Python is a package of its own, `eess` (`packages/core/python`), which every dialect's Python builder stands on
(plan 0686, task 82): what a rule raises and returns, `pattern()`, `eess.Rule`, a rule of any dialect, and the command `eess`.
`eess-py` brings it, and reads as before but for `eess_py.Terminals`, which is `eess_py.Rule`. An error it raises is called
`eess.ArchRuleError` in a traceback, where it was `eess_py._refusals.ArchRuleError`. `eess-py` takes a range of `eess` and names
no engine, as npm's dialects do, and a version beside one it does not take is refused by name when it is imported.
