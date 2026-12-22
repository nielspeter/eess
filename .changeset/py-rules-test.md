---
'eess-py': none
---

`test_architecture = rules_test(RULES)`: eess-py makes the pytest test of a rule file's rules, one for each, named by its
id, and judges each itself, so there is no `.check()` to forget (bug 0891). An empty `RULES`, or an entry that is no
rule, fails the run. pytest is imported only where it is called. Nothing is published.
