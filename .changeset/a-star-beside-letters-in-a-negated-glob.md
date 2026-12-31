---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A check that was green can turn red**: `onlyImportFrom('**', '!**/*.test.ts')` passed over every import there is, and said nothing (bug 1227). The `'**'` allows what the `'!…'` was to take out, for an import is allowed where any one of the globs allows it. eess-ts said so already of a `'!…'` made of whole names, `'**', '!src/infra/**'`. It says so now where a `*` stands beside letters too, `'!**/*.test.ts'`, `'!src/infra/d*'`, `'!node:*'`, in `onlyImportFrom()`, `onlyImportFromWithOptions()`, `onlyDependOn()` and `onlyBeImportedVia()`, and in the `shared` of `layeredArchitecture()` and `strictBoundaries()`:

```
A glob of this rule's import condition takes nothing out: an import is allowed where any one of the step's
globs allows it. Each import that "!**/*.test.ts" names is allowed by "**", and it allows every other,
so the step can find none. Write two steps: .onlyImportFrom("**").andShould().notImportFrom("**/*.test.ts").
```

No baseline or comment takes the finding away. Write the steps that it gives. If the rule then finds imports, they were there before, and the rule did not see them. What a glob matches is as it was, and a rule that finds an import is not told this.

In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.
