---
'@nielspeter/eess-ts': minor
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

**A check that was green can turn red.** Who is affected: a rule with a predicate, condition or matcher of your own that keeps a node from one call to the next, or shares nodes with another function or rule. What it now reports was there before: look at each finding, and mend the code or accept it in your baseline. And one that was red can turn green: a condition that visits each file once, by a set of its own made outside the function, finds nothing when the same rule is evaluated a second time in one process. To start afresh for each run, clear what it keeps. eess's own rules are not affected.

**One case is still wrong, as before: a file eess builds no view of** (bug 1148). What your function reaches from it (a file, a class, a type) is another object there than elsewhere, and so is that file itself in `p.getSourceFiles()`. Such a file is rare in TypeScript; in JavaScript it is most often one with a `@typedef`, `@callback`, `@overload` or `@import` in a comment. Keep what they say instead of the objects, which is right in every project: `file.getFilePath()`, for a class its file's path and its name, for a type `getText()`.
