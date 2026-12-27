---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py's engine judges a predicate or a condition that the rule's author wrote, over `functions` (plan 0686, task 58):
`satisfy()` calls it back once for each function, and what it answers but true, false or why it cannot judge refuses the
rule by name. The Python builder does not write such a rule yet, and nothing is published from this branch.
