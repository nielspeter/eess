---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A check that was green can turn red**: `slices(p).assignedFrom({ app, infra }).should().notDependOn('ap')` passed, whatever imports `app` (bug 1208). A name that is no key of `assignedFrom()`'s map was left out, so one letter, or a layer renamed in the map alone, turned the rule off. In `notDependOn()` such a name is a finding of the rule now:

```
notDependOn() names "ap", which is no slice of this rule: assignedFrom() defines "app" and "infra", so
nothing is asked of that name and what it was written for passes. Write the name as assignedFrom() has it,
or define the slice there.
```

So is an order of which fewer than two layers are in the map, `respectLayerOrder('infra', 'ap')`, where the map has another that the order does not name: nothing is compared then; and a condition that names no slice: `notDependOn()`, or `respectLayerOrder(...order)` where `order` is empty. No baseline and no `.excluding()` takes the finding away, and what the other names find is shown beside it.

You are affected where `notDependOn()` after `assignedFrom()` names something that is not in its map, or where an order has one layer in the map or none, and leaves out a layer that the map does have. In every other order a layer that is not in the map is passed over, as `respectLayerOrder()` always has: one order may be kept for several packages, one with a single layer too. A misspelt layer is passed over in the same way, so look at yours once. A slice that is in the map and holds no file is as it was, and so is every name after `matching()`, whose slices are the folders there are.

In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.
