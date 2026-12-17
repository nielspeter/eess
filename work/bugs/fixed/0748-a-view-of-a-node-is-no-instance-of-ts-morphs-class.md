# Bug 0748: a view of a node is no instance of ts-morph's class, and says so in silence

## Status

- **State:** Draft — reproduced on 1.0.3; no red test.
- **Severity:** High — `node instanceof ClassDeclaration` and `node.constructor.name === 'ClassDeclaration'` in a
  custom rule are false for every class, so a rule that selects by one passes over what it forbids, with no
  error. `instanceof` is the ordinary way to narrow a type in TypeScript. ts-morph's own documentation tells
  nodes apart with `Node.isClassDeclaration(node)`, which is answered right.
- **Origin:** self-found · [bug 0743](./fixed/0743-a-types-compilertype-answers-undefined-for-its-flags.md)'s list of
  the uses of a view that read no member of it; `constructor`, its enforcement review
- **Reported:** 2026-12-16

## Symptom

With ts-morph's own nodes each of these is true for a class. With the native view's each is false, with
ts-morph 27 and 28:

- `c instanceof ClassDeclaration`, and so `type instanceof Type`, `project instanceof Project`
- `c.constructor.name === 'ClassDeclaration'`
- `c.constructor === ClassDeclaration`, `type.constructor === Type`

## Reproduction

Over the first statement of a file that declares a class, with the classes imported from `ts-morph`:
each of the above is false, beside `Node.isClassDeclaration(c)`: true.

## Root cause

The view is eess-ts's own class, and eess-ts loads no ts-morph
([bug 0725](./fixed/0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md)), so nothing puts
ts-morph's prototype or constructor behind it. `instanceof` reads only the object's prototype; a proxy can
answer or throw there, but printing, comparing and cloning an object read it too, and it is not told who asks.

## Fix

Not built. [Spike 0755](../spikes/0755-can-a-view-be-an-instance-of-ts-morphs-class.md) measured the design and
recommends it: the guard answers the prototype, and `constructor` the class, of the ts-morph this process has loaded,
and refuses by name where it sees more than one. The spike also found the same defect in an error: `error instanceof
InvalidOperationError` is false for what `asKindOrThrow()` throws. Until then the guide says to use
`Node.isClassDeclaration(node)`.

## Verification

- [ ] Red test written first: a rule that selects by `instanceof`, and one by `constructor`, through
      `eess-ts check`.
- [ ] `npm run validate` green.

Deferred: none
