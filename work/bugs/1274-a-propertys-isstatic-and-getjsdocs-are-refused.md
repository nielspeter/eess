# Bug 1274: a condition of the reader's own that asks isStatic(), isReadonly() or getJsDocs() is refused

## Status

- **State:** Draft. Reproduced through the public door on the packages of the coming release.
- **Severity:** Low. The rule fails by name and passes nothing. They are common questions, though: the guide itself asked all three.
- **Origin:** self-found, running the examples of the guide for [bug 1273](./fixed/1273-examples-of-the-guide-that-do-not-run.md)
- **Reported:** 2026-12-30

## Symptom

```ts
const noPublicFields = defineCondition<ClassDeclaration>('have no public fields', (elements) => {
  for (const cls of elements) for (const prop of cls.getProperties()) prop.isStatic()
  return []
})
classes(p).should().satisfy(noPublicFields).check()
```

```
eess-native declined rule "(no id)" (rule-kind-not-ported): a hand-written condition asked the native view what it does
not answer: EessViewError: isStatic() on a PropertyDeclaration (…): the native view does not answer this method
```

TypeScript accepts it, for the node is typed as ts-morph's. Asked one by one of a class and its members, and refused in the same way:

- a property: `isStatic()`, `isReadonly()`, `getJsDocs()`, `hasModifier()`, `hasScopeKeyword()`, `getCombinedModifierFlags()`;
- a method: `isStatic()`, `hasModifier()`, `getJsDocs()`;
- a class: `getJsDocs()`, `getImplements()`, `isDefaultExport()`, `getStaticMethods()`, `getInstanceProperties()`, `getInstanceMethods()`, `getDerivedClasses()`, `getTypeParameters()`.

`getModifiers()`, `getScope()`, `isAbstract()`, `isAsync()`, `getExtends()` and `getLeadingCommentRanges()` are answered, and with them most of the above can be written by hand.

## Root cause

The view answers the members that were built for it, and refuses the rest by name, as `docs/custom-rules.md` says. These were not built.

## Fix

Not decided. Those that read a modifier can be answered from `getModifiers()`. `getJsDocs()` hands out nodes, so it needs a view of a JSDoc comment. The refusal could also name the member to ask instead, as it does for some.

## Verification

- [ ] Red test written first, through the public door: the members that are to be answered, asked of a class beside ts-morph's own answers.
