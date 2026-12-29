---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**Findings about what a file exports can go quiet** (bug 1165), in declaration files and in a `declare global`. In a `.d.ts` file with an `import` or an `export`, TypeScript exports every declaration at the top, with the word `export` or without it. eess-ts took those without it for not exported:

```ts
export function f(): number
declare function g(): void // exported too
```

A finding of `areNotExported()` or `beExported()` on such a declaration goes, and so does one that says that a class does not extend a base it takes from such a file by `import * as`.

What stands in a `declare global { … }` is no export of its file, in a `.ts` file as in a `.d.ts`. `noUnusedExports()`, `haveMaxExports()` and `exportSymbolNamed()` took an `export interface Window` in one for such, and do no longer.

**A check that was green can turn red**, for the same declarations:

- Rules with `areExported()` or `exportSymbolNamed()` select them now.
- `noUnusedExports()` reports those that no other file uses, so also a type that only its own file reads, as an `interface Options` for the function below it. An `export {}` in the declaration file says that only what has the word is exported, and that finding goes.
- `haveMaxExports()` counts them, also in an ordinary `.ts` file with an `export * from` such a file.
- `that().extend('Base')` and `implement()` select a class they passed over, whose base comes from such a file by `import * as`, or under another name through a barrel.
- A rule with `areNotExported()` whose every subject was such a declaration has nothing left to judge, and says so ("examined 0 subjects").

Who is affected: a project with declaration files of its own among its source files (`.d.ts`, `.d.mts` or `.d.cts`), or with an `export` in a `declare global`. A file with an `export { … }`, an `export * from`, an `export =` or an `export default` of a name exports what it says, as before. In eess-ts since 1.0.0; the engine does this, so an eess-ts of version 1 that you do not update has it too, once its kernel is this one.
