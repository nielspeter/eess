---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py: with `runs="members"`, what only the run of an outer member selects in a member nested in it is counted among what the rule examined. It was judged and not counted, so `.expect_empty()` passed over it, and a rule that holds there was red for examining nothing (bug 0960).
