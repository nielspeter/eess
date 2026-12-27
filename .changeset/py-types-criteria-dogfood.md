---
'eess-py': none
---

eess-py's types are held by tests, and hold more (plan 0686, tasks 60 to 62): a step or a target that takes
names takes at least one, `project(ignore=…, script_dirs=…)` take a list or a tuple and no longer a single text,
and a rule has no truth value, so `assert <rule>` raises where it passed with nothing judged. The fail-closed
criteria of proposal 016 that still apply are tests, and the repository's first rule file in Python,
`arch_rules.py`, holds the package to the standard library and `eess-binding`. eess-py is not published.
