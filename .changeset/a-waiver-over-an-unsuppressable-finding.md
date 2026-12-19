---
'@nielspeter/eess-binding': patch
'@nielspeter/eess': patch
'@nielspeter/eess-ts': patch
'@nielspeter/eess-md': patch
---

A waiver comment that covers a finding no waiver can suppress (a predicate's cause, an instrument
that ran out, a finding a condition marks `bypassFilters`) is no longer said to be stale (bug 0817).
It now says:

```text
[eess] Exclusion comment for '<id>' at <file>:<line> covers a finding no waiver can suppress, so it waived nothing; it is not stale. That finding is not a verdict on the code: it says this rule could not judge what it names, and waiving it would pass what was never checked. Fix the cause its Fix: line names; the waiver applies again once the rule can judge that line.
```

A waiver that reaches no finding is still called stale, as before.
