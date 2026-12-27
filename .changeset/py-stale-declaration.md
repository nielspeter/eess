---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py says a stale `.expect_missing(…)` as a finding of the rule, not as a refusal: a name that no condition of the rule
has in `modules_named()` and no step asks for is "this rule's .expect_missing("yaml") is stale: …", with "Remove the
declaration." It fails every door as the refusal did: no exclusion or waiver applies, `.warn()` does not lower it, and
`.select()`, which hands back no finding, refuses it by name.
