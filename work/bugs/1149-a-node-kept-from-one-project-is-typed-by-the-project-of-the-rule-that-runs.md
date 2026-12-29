# Bug 1149: a node kept from one project is typed by the project of the rule that runs

## Status

- **State:** Draft. Reproduced on `@nielspeter/eess-ts` 1.0.7 and on this tree; 0.16.0 answers right.
- **Severity:** High by the board's words, a **false green** in released code: a type is read wrong, and nothing says so. Its reach is small: it takes two `project()`s with other compiler options, and a node of the first asked for its type while, or after, a rule over the second runs.
- **Origin:** self-found · the review of [bug 1144](./fixed/1144-a-node-a-rules-own-function-keeps-is-not-the-node-the-next-call-is-handed.md)'s fix, 2026-12-29. It is not of that fix, but the page now says that a node may be kept.
- **Reported:** 2026-12-29

## Symptom

One file, `export const maybe: string | null = null`, and two projects over it: one with `strict`, one without. A rule over the
strict project keeps the declaration, and `kept.getType().getText()` is asked three times:

| asked                             | 0.16.0           | 1.0.7            | this tree        |
| --------------------------------- | ---------------- | ---------------- | ---------------- |
| in the rule over its own project  | `string \| null` | `string \| null` | `string \| null` |
| in a rule over the other project  | `string \| null` | **`string`**     | **`string`**     |
| after that rule, outside any rule | `string \| null` | **`string`**     | **`string`**     |

## Reproduction

```js
const of = (n) => project(`tsconfig.${n}.json`)
let kept
const rule = (p, look) =>
  modules(p)
    .that()
    .satisfy(definePredicate('be looked at', (f) => (look(f), true)))
    .should()
    .notImportFrom('**/nowhere/**')
    .violations()
rule(of('strict'), (f) => (kept = f.getVariableDeclarations()[0]))
rule(of('loose'), () => console.log(kept.getType().getText())) // string
console.log(kept.getType().getText()) // string
```

## Root cause

A node asks its types of the record of views that handed it (`FileObjects.owner`, `packages/ts/src/native-view.ts`), and a
handle has one record for every project it judges. The record's project is that of its last call. So the node of the first
project is looked up, by its file and place, in the program of the second.

## Fix

Not built. A node knows its project's files since [bug 1144](./fixed/1144-a-node-a-rules-own-function-keeps-is-not-the-node-the-next-call-is-handed.md) (`HandedFiles`), so it can name its project
itself, where the record names another: one record for each project of a handle, or the project kept with the files.

## Verification

- [ ] Red test written first, through the public door: the table above, in a rule over the other project and after it.
- [ ] The same for a symbol, `getProject()` and `getExportedDeclarations()` of a kept node.

Deferred: none
