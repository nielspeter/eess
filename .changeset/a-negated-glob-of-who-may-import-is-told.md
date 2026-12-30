---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A check that was green can turn red**: `onlyBeImportedVia('src/**', '!src/old/**')` let the files of `src/old` import the module, and said nothing (bug 1222). An importer is allowed where any one of the globs matches it. `'src/**'` allows what is in `src/old`, so the `'!…'` beside it takes nothing out, and it allows every file outside `src/old` too. A rule that can find nothing for that reason fails now, and says what to write:

```
A glob of this rule's importer condition takes nothing out: an importer is allowed where any one of the step's
globs allows it. Each importer that "!src/old/**" names is allowed by "src/**", and it allows every other, so
the step can find none. Write two steps: .onlyBeImportedVia("src/**").andShould().onlyBeImportedVia("!src/old/**").
```

No baseline or comment takes the finding away, and while it stands the rule's other findings are not shown. Write the steps that it gives, with your own globs in them. If the rule then finds importers, they were there before, and the rule did not see them.

The step with the `'!…'` keeps out all of the folder. To let its index in, write `.onlyBeImportedVia('!src/old/**', 'src/old/index.ts')` there.

You are affected in `onlyBeImportedVia()`, where a glob that ends in `/**` stands above a `'!…'`: `'src/**', '!src/old/**'`, or `'**', '!src/old/**'`. Both have plain names, `*` or `**` between their slashes, and at most one `{a,b}`: of any other glob nothing is told. No preset has that condition.

**What a glob matches is as it was, and a rule that can find an importer is not told this.** `'!src/old/**', 'src/old/index.ts'` allows everyone but the files of that folder, and its index, as it reads. These are as silent as before: `'!src/old/**', '!src/app/**'` lets everyone in, and `'src/app/**', '!src/old/**'` finds an importer in `src/old` alone.

In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.
