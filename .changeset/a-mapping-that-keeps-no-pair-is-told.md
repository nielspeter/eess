---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A test that was green can turn red**: a `crossLayer()` rule whose `mapping()` keeps no pair of files compares nothing, and `.check()`, `.warn()` and `.violations()` passed it (bug 1262). It fails now, and says what there was to compare:

```
mapping() kept no pair of files, so this rule compared nothing and cannot fail. What it could have kept:
12 between the layers "routes" and "schemas".
```

**Who is affected:** you have a `crossLayer()` rule with `haveConsistentExports()`, `satisfyPairCondition()` or a condition of your own, you end it with `.check()`, `.warn()` or `.violations()`, and its `mapping()` returns `true` for nothing: a suffix that was renamed, say. That rule has checked nothing. Under `eess-ts check` and `checkAll()` it was red already, and reads better now: the text told you to write `.expectEmpty()`, which `crossLayer()` refuses.

**What to do:** mend `mapping()`. If the files that are to pair are not there yet, or no longer, give their layer a glob of those files alone, and declare it with `.expectMissing('schemas')`. If `mapping()` keeps the pairs that must **not** be, and no pair was the good answer, keep every pair, `mapping(() => true)`, and let `satisfyPairCondition()` find them. No baseline, no comment and no `.excluding()` takes the finding away.

A rule that keeps one pair or more is judged as before, and so is one with `haveMatchingCounterpart()`, which finds each file that has no pair.

In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one. `.expectMissing()` is a step of this release's eess-ts, so there `mapping()` is what to mend.
