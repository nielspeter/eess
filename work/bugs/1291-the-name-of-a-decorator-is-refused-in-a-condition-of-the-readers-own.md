# Bug 1291: a condition of the reader's own that asks a decorator's getName() is refused

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.5.0.
- **Severity:** Low. The rule fails by name and passes nothing, and `getText()` is the way round. None of the five TypeScript projects that a release is tried on has a decorator in its code, or a rule on one.
- **Origin:** self-found, in the spike for ask B of [proposal 042](../proposals/042-py-five-things-a-rule-cannot-yet-say.md)
- **Reported:** 2026-12-31

## Symptom

A rule on the decorators of methods has no word in eess-ts, so an author writes it with `getDecorators()`, which the view answers. The next question is the decorator's name:

```ts
const guarded = defineCondition<ClassDeclaration>('guard each route', (elements, context) =>
  elements.flatMap((cls) =>
    cls
      .getMethods()
      .filter((method) => !method.getDecorators().some((one) => one.getName() === 'Guarded'))
      .map((method) => createViolation(method, `${method.getName()} has no @Guarded`, context)),
  ),
)
classes(p).should().satisfy(guarded).check()
```

```
eess-native declined rule "(no id)" (rule-kind-not-ported): a hand-written condition asked the native view what it does
not answer: EessViewError: getName() on a Decorator (src/a.ts:4): the native view does not read the name of a Decorator
```

TypeScript accepts it, for the node is typed as ts-morph's. Asked one by one of `@Controller('/a')`:

| method                 | the view                               |
| ---------------------- | -------------------------------------- |
| `getText()`            | `@Controller('/a')`                    |
| `getExpression()`      | `Controller('/a')`                     |
| `getName()`            | refused, "does not read the name"      |
| `getArguments()`       | refused, "does not read the arguments" |
| `getFullName()`        | refused, "does not answer this method" |
| `getCallExpression()`  | refused, "does not answer this method" |
| `isDecoratorFactory()` | refused, "does not answer this method" |

**The way round** is the text: `one.getText().replace(/^@|\(.*$/gs, '')` is `Controller`.

`haveDecorator` and `haveDecoratorMatching`, on classes, are the engine's own and not touched by this.

## Root cause

A view answers the members that were built for it, and refuses the rest by name. In TypeScript's tree a `Decorator` has an expression and no name; ts-morph reads the name out of the expression. The view's `getName()` asks the engine for the node's name, which it has none of. [Bug 1274](./fixed/1274-a-propertys-isstatic-and-getjsdocs-are-refused.md) counted the methods that are refused by the kind of node, and `Decorator` was not among the kinds.

## Fix

Not built. The five can be read from the expression, as ts-morph reads them.

## Verification

- [ ] Red test written first, through the public door: the condition above, and the five methods beside ts-morph 27's and 28's own answers for `@A`, `@A()`, `@ns.A(…)` and a decorator with no name.
