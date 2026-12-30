# Bug 1274: a condition of the reader's own that asks isStatic(), isReadonly() or getJsDocs() is refused

## Status

- **State:** Fixed.
- **Severity:** Low. The rule fails by name and passes nothing. They are common questions, though: the guide itself asked all three.
- **Origin:** self-found, running the examples of the guide for [bug 1273](./1273-examples-of-the-guide-that-do-not-run.md)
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

TypeScript accepts it, for the node is typed as ts-morph's.

## Which are refused, and which are called

The methods of ts-morph that read, asked one by one of a node of each kind. ts-morph 27 and 28 have the same ones.

| node                  | read | refused before | refused now |
| --------------------- | ---- | -------------- | ----------- |
| `ClassDeclaration`    | 190  | 137            | 122         |
| `ClassExpression`     | 176  | 125            | 119         |
| `MethodDeclaration`   | 189  | 138            | 123         |
| `PropertyDeclaration` | 152  | 107            | 87          |
| `Parameter`           | 143  | 100            | 88          |
| `FunctionDeclaration` | 189  | 139            | 124         |
| `ArrowFunction`       | 160  | 114            | 108         |
| `FunctionExpression`  | 168  | 120            | 114         |

By name they are 206 methods before, and 176 now. **Three were called**: `isStatic()`, `isReadonly()` and `getJsDocs()`, by the guide before [bug 1273](./1273-examples-of-the-guide-that-do-not-run.md) and by `examples/custom-rules.test.ts`, which is type-checked and not run ([bug 0222](../0222-examples-typecheck-covers-nine-of-sixteen-files.md)). None of the five projects of others that the release is tried on calls one of the 206 of a view. Two test files of one of them call `getInterface()`, `getFunction()` and `getVariableDeclaration()` of a ts-morph project that they make themselves, which eess has no part in.

## Root cause

The view answers the members that were built for it, and refuses the rest by name, as `docs/custom-rules.md` says. These were not built.

## Fix

The three, and what belongs with them:

- **The modifiers.** `hasModifier()`, `getFirstModifierByKind()`, `isStatic()`, `isReadonly()`, `isAmbient()`, `isParameterProperty()`, and the `has…Keyword()` and `get…Keyword()` of each modifier. `getModifiers()` itself was refused for an index signature, a namespace, a type parameter, a constructor type, a variable's declaration list and `import x = …`, of which the engine names no role for the modifiers. They are read from the node's first list, which can be nothing else there.
- **The JSDoc.** `getJsDocs()`; of a comment `getTags()`, `getDescription()`, `getInnerText()`, `getComment()`, `getCommentText()` and `isMultiLine()`; of a tag `getTagName()`, `getTagNameNode()`, `getComment()` and `getCommentText()`. The nodes were in the view already. The words of a comment are TypeScript's own parser's, which is given that one comment, in the column it stands in; no program is built.

Two answers changed beside them, both to ts-morph's own. `asKindOrThrow()` names a kind by the first of its names, `AbstractKeyword` and not `FirstContextualKeyword`. A class in a file such as `x.d.css.ts` is ambient, so `getMembers()` keeps its methods with no body.

### What stays refused

Nobody calls these, so each is refused by name:

- **where a node stands among others**: `forEachChild()`, `getChildAtIndex()`, `getFirstChild()`, `getLastChild()`, `getNextSibling()`, `getPreviousSibling()`, `getParentWhile()`, `getParentIf()`, `getChildIndex()`, `getDescendantAtPos()` and their variants; `getIndentationLevel()`, `isFirstNodeOnLine()`, `getStartLinePos()` and the widths of trivia;
- **the compiler's own**: `getCompilerModifiers()`, `getCombinedModifierFlags()`, `getFlags()`, `getNodeProperty()`, `getLocals()`, `getSymbolsInScope()`, `getSignature()`, `getContextualType()`, `findReferences()`, `getDerivedClasses()`; and `getStructure()`, `wasForgotten()`;
- **of a class**: `getImplements()`, `getHeritageClauseByKind()`, `getMember()`, `getMethod()`, `getStaticMethods()`, `getInstanceMethods()`, `getStaticProperties()`, `getInstanceProperties()`, `getStaticMembers()`, `getInstanceMembers()`, `getStaticBlocks()`, `getMembersWithParameterProperties()`, `getGetAccessor()`, `getSetAccessor()` and the singular of each;
- **of a function or a method**: `isGenerator()`, `getParameter()`, `getReturnTypeNode()`, `getBodyText()`, `hasBody()`, `getOverloads()`, `getImplementation()`, `isOverload()`, `isImplementation()`, and the statements in it one by one (`getStatement()`, `getInterfaces()`, `getEnums()`, `getTypeAliases()`, `getModules()`, `getVariableDeclaration()`);
- **of a property or a parameter**: `hasQuestionToken()`, `hasExclamationToken()`, `hasInitializer()`, `isOptional()`, `isRestParameter()` and the token of each;
- **of a declaration**: `isDefaultExport()`, `isNamedExport()`, `getTypeParameters()`, `getDecorator()`, `getParentModule()`;
- **the rest of the `…OrThrow()`** of a method above or of one that is answered: `getNameOrThrow()`, `getBodyOrThrow()`, `getExtendsOrThrow()`, `getFirstAncestorOrThrow()`.

## Verification

- [x] Red test first: `packages/ts/tests/core/the-modifiers-and-jsdoc-of-a-node.test.ts`. Each method is asked of every node that has it, over files of every form and over the fixture projects of eess-ts, beside ts-morph 27's and 28's own answers; and a condition asks the three through the public door.
- [x] The same comparison once by hand over this repository, four of the projects and the declaration files of TypeScript, ts-morph and Node: 314,000 nodes of the kinds that have modifiers, and 32,600 comments and tags. The `…OrThrow()` methods, `hasModifier()` and `getFirstModifierByKind()` were left out of it, and are held in the test. It found one fault of the first version of this fix, which is mended and in the test: `getTagNameNode()` of `<Menu.Item>`, answered before, threw.
- [x] The examples of `docs/custom-rules.md` and `docs/what-to-check.md` ask the three again.
