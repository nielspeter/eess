---
'@nielspeter/eess-ts': patch
---

A custom rule that selected by `node instanceof ClassDeclaration`, or by `node.constructor`, found nothing: both
were false for every node, so the rule passed over what it forbids, with no error. They are now answered as on
ts-morph's own objects (bug 0748). **A check that was green can turn red**, and what it reports is what the rule
was written to find.

- **What is answered.** `instanceof` with any class you import from `ts-morph`, `constructor === ClassDeclaration`
  and `constructor.name`, for a node, a type, a symbol, a comment range and a project. What `asKindOrThrow()` and
  its siblings throw is an instance of ts-morph's `InvalidOperationError`.
- **What is refused.** The same questions, where a process has loaded two copies of ts-morph, also two of one
  version, and eess-ts cannot tell which of them the rule imports. The message names both. eess-ts cannot see who asks, so
  there `expect(node).toEqual(…)`, and the message when an `expect(node)` fails, are refused too.
- **What to do there.** Install one copy of ts-morph, or ask `Node.isClassDeclaration(node)`, which compares no class.
- **What can still pass wrongly.** With two copies loaded, `error instanceof InvalidOperationError` is false. So is
  `instanceof` for a node of a file that eess-ts's engine has no view of, when your rule imports another copy than the
  project's. A ts-morph newer than 28.0.0 that gives a kind of node another class is answered with the old one. The
  guide's "A repository with two ts-morph versions" has the rarer cases.
- **What else changes.** A copy of a node (lodash's `clone()`) has ts-morph's prototype, so its methods throw, as
  those of a copied ts-morph node do. After `Object.freeze(node)`, `instanceof` is refused.
