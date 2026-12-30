---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

`.expectMissing()` declares that what a rule forbids is not there: not yet, or no longer (plan 1248).

```ts
modules(p).should().notImportFrom('src/legacy/**').expectMissing('src/legacy/**')
modules(p).should().notImportFrom('src/v1/**').expectMissing('src/v1/**', { not: 'src/v2' })
slices(p).assignedFrom(layers).should().respectLayerOrder('ui', 'data').expectMissing('data')
```

It takes a glob of `notImportFrom()` or `onlyHaveTypeImportsFrom()`, a key of `assignedFrom()`, a layer of `crossLayer()`, or after `slices().matching()` a name in `notDependOn()` or `respectLayerOrder()`, each as the rule has it. It turns nothing off: an import of what is declared is found.

A wrong declaration fails the rule, and no `.excluding()`, comment or baseline takes that away: where the rule names no such text, where a file, a folder or an import is there now, and where a name one letter off is there, `src/infra` for `src/infar/**`. If the text is right, `{ not: 'src/infra' }` says so. The name of a package, `knex`, is refused: a ban on one is never held to be dead.

No rule that you have now is judged otherwise. Nothing asks for the declaration yet; a 2.0 may ask it of a ban whose target is nowhere, and you can write it before then.

It needs the engine of this release: an older one refuses the step by its name.
