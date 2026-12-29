---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
---

**What your function keeps of one call is what the next call is handed.** From 1.0.0 to 1.0.7 a node was one object only within one call of your function (bug 1144). A rule whose predicate collects nodes and whose condition looks them up found none, and passed over what it forbids:

```ts
const seen = new Set<SourceFile>()
const collect = definePredicate<SourceFile>('be collected', (file) => {
  seen.add(file)
  return true
})
```

Now a node is one object per project, file and node for as long as the project's files stay unchanged, in every call, function and rule over one `project()`: in a `Set` or a `WeakSet`, as a `Map` key, with `===`. The same holds of the `ArchFunction` a `functions()` rule hands you, of the elements of `calls()` and `jsxElements()`, of a node's comment ranges, and of the files `p.getSourceFiles()` lists. It is what 0.16.0 gave. Two `project()`s over one file still hand you two objects.

**A check that was green can turn red.** Who is affected: a rule with a predicate, condition or matcher of your own that keeps a node from one call to the next, or shares nodes with another function or rule. What it now reports was there before. eess's own rules are not affected.

**In a project with a file eess builds no view of, your functions are handed ts-morph's own nodes, for every file.** Such a file is rare in TypeScript; in JavaScript it is one with a `@typedef`, `@callback`, `@overload` or `@import` in a comment (bug 1140). Before, that file came from ts-morph and the others from eess, so a file both led to was two objects and a rule could pass over a breach. eess says once on stderr which file it is; nothing need be done. Three things change in such a project:

- **Without `ts-morph` where your project finds it, every rule with a function of your own is refused**, by a message that says what to add. It is a peer dependency of eess-ts. npm installs it for you. pnpm installs it where only eess-ts finds it, so there, and with Yarn, declare it: `pnpm add -D ts-morph`.
- A function that walks an import into that file is judged, where the rule was refused. A matcher of your own over that file is refused as before.
- `p.getSourceFiles()` reads a ts-morph project at once, which takes some seconds in a large one.
