---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A check that was green can turn red**: a condition that forbids what a list names passed where the list was empty, whatever the code is (bug 1271). Nobody writes `notDependOn()` with no names by hand. A list that is spread into it does, once it has become empty:

```ts
const old = readdirSync('src/features').filter((name) => name.startsWith('old-')) // [] since the last was renamed
slices(p)
  .matching('src/features/*/')
  .should()
  .notDependOn(...old)
```

It is a finding of the rule now:

```
notDependOn() names no slice, so it asks nothing and can never fail. Name the slices that it is about. Where the
list is rightly empty, leave this condition out while it is, and the whole rule if it has no other.
```

**Who is affected:** you give an empty list to `notDependOn()` or `respectLayerOrder()` of a `slices()` rule, or to `notImportFrom()`, `notImportFromWithOptions()`, `onlyHaveTypeImportsFrom()`, `mustNotDependOn()` or `typeOnlyFrom()` of a `modules()` rule. It is told also where the rule has other conditions, beside what those find; `eess-ts doctor` tells it where it has none. No baseline, no comment and no `.excluding()` takes it away.

**What to do:** look at why the list is empty; a folder it is read from may have moved. If it is rightly empty, one rule for each package say, of which one forbids nothing, leave the condition out while it is: `if (old.length > 0)`.

A condition that allows a list is as it was: `onlyImportFrom()` with none allows nothing, and finds every import. So are a predicate, `.that().notImportFrom()`, the presets, and a rule with `.expectEmpty()`.
