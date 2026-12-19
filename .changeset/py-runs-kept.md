---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py judges a workspace's runs of pytest without making them again for each rule: each run's
resolver and what it keeps of the project's modules are kept with the held project for the rules after
it, keyed by everything they were made from, and let go with the read (spike 0800). The same findings,
in about half the time on a workspace of twenty members. Nothing is published from this branch.
