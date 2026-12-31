---
'@nielspeter/eess-ts': minor
---

A condition or a predicate of your own may ask a node for its modifiers one by one, and for its JSDoc (bug 1274). `prop.isStatic()`, `prop.isReadonly()` and `method.getJsDocs()` were refused, and the rule failed with "the native view does not answer this method", though TypeScript accepts them. The guide's own examples asked all three.

Answered now, each as ts-morph 27 and 28 answer it:

- **modifiers**, of any node that ts-morph gives the method: `isStatic()`, `isReadonly()`, `isAmbient()`, `isParameterProperty()`, `hasModifier()`, `getFirstModifierByKind()`, the `has…Keyword()` of `export`, `default`, `override`, `accessor` and a scope, and the `get…Keyword()` of each. `getModifiers()` is answered for an index signature, a namespace, a type parameter, a constructor type and `import x = …` too, where it was refused;
- **JSDoc**: `getJsDocs()`; of a comment `getTags()`, `getDescription()`, `getInnerText()`, `getComment()`, `getCommentText()` and `isMultiLine()`; of a tag `getTagName()`, `getTagNameNode()`, `getComment()` and `getCommentText()`.

What the view does not answer is refused by name, as before: a refusal fails the rule and never passes it.
