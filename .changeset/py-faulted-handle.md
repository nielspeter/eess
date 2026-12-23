---
'@nielspeter/eess-binding': none
'eess-py': none
---

Where the engine itself fails on a rule, eess-py reports that rule and judges the next ones: the handle that failed has a
new engine. Until now every later rule was answered with the first one's failure (bug 0886). Node's host did this already,
and nothing is published from this branch.
