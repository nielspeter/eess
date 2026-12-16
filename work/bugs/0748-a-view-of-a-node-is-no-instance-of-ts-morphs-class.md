# Bug 0748: a view of a node is no instance of ts-morph's class, and says so in silence

## Status

- **State:** Draft — reproduced on 1.0.3; no red test.
- **Severity:** Medium — `node instanceof ClassDeclaration` in a custom rule is false for every class, so a
  rule that selects by it passes over what it forbids, with no error. ts-morph's own documentation tells
  nodes apart with `Node.isClassDeclaration(node)`, which is answered right.
- **Origin:** self-found · [bug 0743](./fixed/0743-a-types-compilertype-answers-undefined-for-its-flags.md)'s list of
  the uses of a view that read no member of it
- **Reported:** 2026-12-16

## Symptom

With ts-morph's own nodes `node instanceof ClassDeclaration` is true for a class. With the native view's
it is false for every node, as are `type instanceof Type` and `project instanceof Project`.

## Reproduction

`c instanceof ClassDeclaration`, imported from `ts-morph`, over the first statement of a file that
declares a class: false, beside `Node.isClassDeclaration(c)`: true.

## Root cause

The view is eess-ts's own class, and eess-ts loads no ts-morph
([bug 0725](./fixed/0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md)), so nothing puts
ts-morph's prototype behind it. `instanceof` reads only the object's prototype; a proxy can answer or
throw there, but printing, comparing and cloning an object read it too, and it is not told who asks.

## Fix

Not built. The guide says to use `Node.isNode(node)`. To weigh: where the rule's process has loaded a
ts-morph (`packages/ts/src/native-readers.ts` knows which), answering its class's prototype.

## Verification

- [ ] Red test written first: a rule that selects by `instanceof`, through `eess-ts check`.
- [ ] `npm run validate` green.

Deferred: none
