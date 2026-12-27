---
'@nielspeter/eess': none
'eess-py': none
---

`eess baseline <rules.py>… --output <file>` and `eess check --baseline <file>` in eess's Python command line
(plan 1063): what the rules find now is written once, and a run passes on those and fails on a new finding, for
the rules of every dialect written in Python. The summary line says how many findings the baseline held back.
`docs/python.md` has the section an adopter follows, with what a baseline is and is not. Nothing of the npm
packages changes: the command line is Python's.
