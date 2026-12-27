---
'@nielspeter/eess': none
'@nielspeter/eess-md': none
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-md's rules, written in Python, are judged (plan 0686, task 82, part b2): `check()`, `warn()`, `violations()` and
`eess check`, on the documents as they were when `corpus()` or `corpus_from_text()` was called. The engine holds each corpus once
for the process and refuses by name one that it did not load or has let go, so a rule is never judged on another. The kernel's
own `terminal` says pass or fail, for Python as for Node. The presets are refused by name until they are judged too. A rule file
may hold the rules of eess-py and eess-md together, and one report counts them. A rule asks the engine of its steps as it is
written where TypeScript's builder does, and at no other, and a list of columns that came out empty is refused. What TypeScript's
packages answer is the same.
Nothing is published.
