---
'@nielspeter/eess-ts': patch
---

A custom rule that read `type.compilerType.flags` or `symbol.compilerSymbol.flags` got `undefined`, so
`flags & TypeFlags.Union` was `0` and the rule passed over what it forbids, with no error. Such a read is
now refused by name (bug 0743). **A check that was green can turn red.**

- **What was wrong.** eess-ts hands your function its own view of a node, a type or a symbol, without
  TypeScript's compiler objects behind it. A method it lacks was refused when called; a property was not.
  It held for `type.compilerType`, `symbol.compilerSymbol`, a comment range's `compilerObject`, and
  `node.getProject()`'s `compilerOptions` and `manipulationSettings`, with any ts-morph version.
- **What you see now.** The rule fails with `EessViewError: compilerType on a Type: …`, whether the
  property is tested, compared, destructured or read through `?.`. A comment range's `wasForgotten()` and
  `getSourceFile()` are refused by name too. A name that ts-morph's object does not
  have is `undefined`, as on ts-morph's.
- **What to do.** Ask the view: `type.isUnion()` or `type.getFlags()`, `symbol.getFlags()` or
  `symbol.hasFlags()`, `range.getPos()`, `node.getProject().getCompilerOptions()`. The guide's `definePredicate()`
  section has each.
- **Now answered right.** `'getName' in node` is true where ts-morph's node has that method and false where
  it has not; it was true for a source file, which has none. `Node.isNode()` of a type, a symbol, a project
  or a function is false; it was true. `node.compilerNode === node.compilerNode` is true. ts-morph's guards
  for its comment nodes (`Node.isCommentStatement()`) answer on every other node, and `haveNameMatching()` and
  its siblings answer for a symbol; both were refused.
- **What can still pass wrongly.** `node instanceof ClassDeclaration` is false for every node, and so is
  `node.constructor.name === 'ClassDeclaration'` (bug 0748): use `Node.isClassDeclaration(node)`. A member
  that a ts-morph newer than 28.0.0 adds is `undefined`, not refused.
