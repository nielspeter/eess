---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
'eess-py': minor
---

**Each run says some lines more**: how much each rule looked at. A rule whose glob had come to match 2 files, where it matched 200, passed in the same words as one that looked at all of them (bug 0174). `eess-ts check` and `eess check` write now, after the summary:

```
✓ eess-ts — 3 rules across 1 file · 0 failing (0.4s)
  what each rule looked at:
    1 of 214 modules: `api/no-express`
    38 of 214 modules: `domain/no-infra`
    all 1290 functions: `no-eval`
```

It is no finding and no exit code changes: a rule about one file looks at one, and that is right. A run of more than eight rules names eight at most, those that looked at the smallest part. Where every rule looked at everything it is one line, `every rule looked at everything: all 214 modules`, and the number is worth reading: a `tsconfig.json` that has come to load 3 files gives a green run too. A rule that does not say it, one of eess-md or of a builder class that you wrote, is counted: `(1 other rule does not say)`. With hundreds of rules the lines cannot tell you which one shrank. The guide says how to compare the JSON of two runs for that.

In `--format json`, `rules` has an entry for each rule, with `rule`, `ruleId`, `examined`, `unit`, and `of` where there is a whole. It stands after `violations` now, and it is there in each run of eess-ts, where it was there only for a rule with `.expectMissing()`. The keys that were there are as they were. In `--format github` the lines are in the log, and no annotation.

What `.violations()` answers has `looked`, the same entries, in a merged receipt one for each of its rules; the type is `LookedAt`.

For eess-py: it said the one rule that looked at least, and says the lines above now. Each entry of `rules` has `unit` as well.

Under a test runner nothing more is printed. You have to update eess-ts for the lines: an eess-ts that you do not update writes what it wrote, on this kernel too.
