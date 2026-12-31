---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A check that was green can turn red**: `haveFields()` and `acceptArgs()` of a GraphQL `schema()` rule passed where they were given an empty list, whatever the schema is (bug 1272). Nobody writes that by hand; a list that is spread into the call, and has become empty, does. It is a finding of the rule now, as it is for `notImportFrom()` and `notDependOn()`:

```
acceptArgs() names no argument, so it asks nothing and can never fail. Name the arguments that it is about.
Where the list is rightly empty, leave this condition out while it is, and the whole rule if it has no other.
```

It is told also where the rule has other conditions, beside what those find, and `eess-ts doctor` tells it where it has none. No baseline, no comment and no `.excluding()` takes it away. A rule with `.expectEmpty()` is as it was.

In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.
