---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A check that was green can turn red**: `onlyImportFrom('src/**', '!src/infra/**')` passed over every import there is, and said nothing (bug 1260). An import is allowed where any one of the globs allows it. `'src/**'` allows what is in `src/infra`, so the `'!…'` takes nothing out, and it allows everything outside `src/infra` too. A rule that can find nothing for that reason fails now, and says what to write:

```
A glob of this rule's import condition takes nothing out: an import is allowed where any one of the step's
globs allows it. Each import that "!src/infra/**" names is allowed by "src/**", and it allows every other,
so the step can find none. Write two steps: .onlyImportFrom("src/**").andShould().notImportFrom("src/infra/**").
```

No baseline or comment takes the finding away, and while it stands the rule's other findings are not shown. Write the two steps, with your own globs in them. If the rule then finds imports, they were there before, and the rule did not see them. The second step forbids all of the folder. To keep an exception, write `.onlyImportFrom('!src/infra/**', 'src/infra/index.ts')` in its place.

You are affected in `onlyImportFrom()`, `onlyImportFromWithOptions()` and `onlyDependOn()`, and in the `shared` of `layeredArchitecture()` and `strictBoundaries()`, where a glob that ends in `/**` stands above a `'!…'`: `'src/**', '!src/infra/**'`, or `'**', '!src/infra/**'`. Both have plain names, `*` or `**` between their slashes, and at most one `{a,b}`: of any other glob nothing is told.

**What a glob matches is as it was, and a rule that can find an import is not told this.** `'!src/infra/**', 'src/infra/index.ts'` allows all but that folder, and its index, as it reads. These are as silent as before, and find fewer imports than they read as: `'!src/infra/**', '!src/old/**'`, `'src/shared/**', '!src/infra/**'`, `'src/app/**', '!**/*.test.ts'`. `'**', '!**/*.test.ts'` finds none, and is silent too: write `.notImportFrom('**/*.test.ts')`. Where you want two things of an import, write two steps.

In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.
