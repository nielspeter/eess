---
'@nielspeter/eess-ts': patch
---

A custom rule that selected by `node instanceof ClassDeclaration`, or by `node.constructor`, found nothing: both
were false for every node, so the rule passed over what it forbids, with no error. They are now answered as on
ts-morph's own objects (bug 0748). **A check that was green can turn red**, and what it reports is what the rule
was written to find.

- **What is answered.** `instanceof` with any class you import from `ts-morph`, `constructor === ClassDeclaration`
  and `constructor.name`, for a node, a type, a symbol, a comment range and a project, with ts-morph 27 and 28.
  `error instanceof InvalidOperationError` is true of what `asKindOrThrow()` and its siblings throw.
- **What is refused.** Where one process has loaded two copies of ts-morph, also two of one version, and eess-ts
  cannot tell which of them the rule imports. The message names both. eess-ts cannot see who asks, so there
  Vitest's `expect(node).toEqual(…)` and its printing of a failed one are refused too. `eess-ts check` answers with the rule
  file's ts-morph, unless an import of it brought another.
- **What to do there.** Ask `Node.isClassDeclaration(node)`, which compares no class, or run the rules of each
  ts-morph in a process of its own. Vitest does that by itself.
- **What else changes.** A copy of a node (lodash's `clone()`) has ts-morph's prototype, so its methods throw, as
  those of a copied ts-morph node do. After `Object.freeze(node)`, `instanceof` is refused.
