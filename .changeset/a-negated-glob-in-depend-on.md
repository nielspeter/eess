---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A check that was green can turn red**: any import met `dependOn('src/log/**', '!src/log/old/**')`, one of the old log or of `zod` too, and the rule said nothing (bug 1223). One glob that matches is enough, and a `'!…'` matches all that it does not name. A selection reads its globs in the same way: `.that().notImportFrom('src/infra/**', '!src/infra/pub.ts')` left out each module that imports anything, so its rule judged next to none. Both are told now, as `onlyImportFrom('src/**', '!src/infra/**')` is:

```
A glob of this rule's dependOn() takes nothing out: an import meets it where any one of its globs matches.
Each import that "!src/log/old/**" names is matched by "src/log/**", and it matches every other, so every
import meets it, and it finds only a module that imports nothing. Write two steps:
.satisfy(dependOn("src/log/**")).andShould().notImportFrom("src/log/old/**"). They also find a module that
imports both: something that counts, and something that a "!" names.
```

For the selection it says to write `.satisfy(or(predicateNotImportFrom("src/infra/**"), importFrom("src/infra/pub.ts")))`, which also selects a module that imports both.

The finding stands in the place of what the rule found, a module that imports nothing among it: that is found again by the steps to write. No baseline or comment takes the finding away. What the rule finds then was there before, and the rule did not see it. A `'!…'` alone is as it was, and so is one with exceptions to it, `dependOn('!src/log/**', 'src/log/index.ts')`. What a glob matches is as it was too.

In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.
