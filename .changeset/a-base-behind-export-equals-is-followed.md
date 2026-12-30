---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**Findings about what a class extends or implements can go quiet** (bug 1191): `extend()` and `implement()` follow a base through `export =`, `module.exports` and a namespace now.

```ts
// the types of React end in `export = React`
class Panel extends React.PureComponent {} // extends Component too
```

A finding of `.should().extend('Component')` or `.should().implement(…)` on such a class goes, and one of a rule with `not(extend('Component'))`. It was wrong: the class has the base.

A class is no longer selected by a base that two `export *` of one file give differently: the first of them has the name, as in TypeScript, which reports an error there. Before, the first that led to a class was taken.

**A check that was green can turn red.** `classes(p).that().extend('Component')` selected no class that extends `React.PureComponent`, so a rule about such classes passed over them all. It selects them now, at any depth, as eess-ts 0.16 did and as the docs say. So does a rule with `extend()` or `implement()` where the base:

- comes from a package whose types end in `export =`, React's among them, by a named, a default or a `* as` import;
- is in a CommonJS file: `module.exports = { Base }`, `module.exports = Base`, `exports.Base = Base`;
- is in a namespace: `N.Base`;
- is taken by another name: `const X = n.Base`, `import X = n.Base`, `const { Base: X } = await import('./n')`;
- is an interface behind an alias with type arguments: `React.FC<Props>`.

**Not followed yet** is a base that is declared by name or as a global, and Node's own modules are declared so: `class A extends Transform`, with `import { Transform } from 'node:stream'`, is found by `extend('Transform')` and not by `extend('Stream')`, which 0.16 found. In your project the same goes for a base in a `declare module 'x' { … }`.

**Two faults are gone.** `implement()` ended the whole process where a class implements an alias that leads back to itself (`type P = P2`, `type P2 = P`). And a rule could run for minutes, or without end, where a base is not found behind barrels that hand each other on (`index.ts` has `export * from './a'`, and `a.ts` has `export * from './index'`), from five such files on.

**A rule can be refused**, where a base is not found out after 200,000 names. The message names the files that hand on each other's members, and what to do. It takes CommonJS files that spread many members of each other; barrels do not do it, however many.

`haveMaxExports()`, `exportSymbolNamed()` and `noUnusedExports()` see two more names of a namespace that an `export =` names: `M` of `declare namespace N.M`, and `z` of `export import z = N.a`.

Who is affected: a project with rules on the base of a class, most of all one with React class components. To see which classes a rule selects now, run it once with `.should().notExist()`. In eess-ts since 1.0.0; the engine does this, so an eess-ts of version 1 that you do not update has it too, once its kernel is this one.
