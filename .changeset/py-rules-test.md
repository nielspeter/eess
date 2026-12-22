---
'eess-py': none
---

`test_architecture = rules_test(RULES)`: eess-py makes the pytest test of a rule file's rules, one for each, named by its
id, and judges each itself, so there is no `.check()` to forget (bug 0891). An empty `RULES`, or an entry that is no
rule, fails the run, and so does a call that leaves the test to nothing, as one inside another test. pytest is imported
only where it is called. A rule in `RULES` that ends with `.check()` is told of as that, and `eess check` says "Did you
mean" where Python does. Nothing is published.
