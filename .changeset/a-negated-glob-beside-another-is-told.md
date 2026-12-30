---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A check that was green can turn red**: `onlyImportFrom('src/**', '!src/infra/**')` passed over every import from `src/infra`, and said nothing (bug 1260). An import is allowed where any one of the globs allows it. `'src/**'` allows what is in `src/infra`, so the `'!…'` beside it takes nothing out, and it allows everything outside `src/infra` too. A rule with such a glob fails now, and says what to write:

```
A glob of this rule's import condition takes nothing out: an import is allowed where any one of the step's
globs allows it. Beside another glob, "!src/infra/**" keeps out no import that the other allows, and allows
each that it does not name. Write two steps: .onlyImportFrom("src/**").andShould().notImportFrom("src/infra/**").
```

No baseline or comment takes the finding away, and while it stands the rule's other findings are not shown. Write the two steps that it gives, with your own globs in them. If the rule then finds imports, they were there before, and the rule did not see them.

You are affected where a `'!…'` stands beside another glob, or beside another `'!…'`, in `onlyImportFrom()`, `onlyImportFromWithOptions()` or `onlyDependOn()`, or in the `shared` of `layeredArchitecture()` or `strictBoundaries()`.

What a glob matches is as it was. Nothing is said of a `'!…'` alone, `onlyImportFrom('!src/infra/**')`, nor where each other glob is a part of what the one `'!…'` names: `onlyImportFrom('!src/infra/**', 'src/infra/index.ts')` allows everything but that folder, and its index, as it reads.

In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.
