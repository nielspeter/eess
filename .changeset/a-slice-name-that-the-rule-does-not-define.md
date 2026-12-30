---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A check that was green can turn red**: `slices(p).assignedFrom({ app, infra }).should().notDependOn('ap')` passed, whatever imports `app` (bug 1208). `notDependOn()` and `respectLayerOrder()` left out a name that is no key of `assignedFrom()`'s map, so one letter, or a layer renamed in the map alone, turned the rule off. Such a name is a finding of the rule now:

```
notDependOn() names "ap", which is no slice of this rule: assignedFrom() defines "app" and "infra", so
nothing is asked of that name and what it was written for passes. Write the name as assignedFrom() has it,
or define the slice there.
```

So is a condition that names no slice: `notDependOn()`, or `respectLayerOrder(...order)` where `order` is empty. No baseline and no `.excluding()` takes the finding away, and what the other names find is shown beside it.

You are affected where a condition after `assignedFrom()` names something that is not in its map. If one order is kept for several packages, each with some of its layers, give the condition those that the map has: `respectLayerOrder(...order.filter((name) => name in layers))`. A slice that is in the map and holds no file is as it was, and so is every name after `matching()`, whose slices are the folders there are.

In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.
