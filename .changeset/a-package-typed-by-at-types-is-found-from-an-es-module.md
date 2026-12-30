---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A finding can go quiet, in an ES module under `node16` or `nodenext`** (bug 1251): an import of a package whose types stand in `@types/<name>` behind an `exports` list has a path now. `@types/react`, `react-dom`, `pg` and `markdown-it` are such. So a class that extends React's `PureComponent` is seen to extend `Component`, and `should().extend('Component')` reports it no longer. Nor does `onlyImportFrom('**/@types/react/**')` report the import.

**A check that was green can turn red**, for the same reason: `should().notExist()` over the classes that `extend('Component')` finds, and `notImportFrom('**/@types/react/**')`. Every version from 1.0.0 passed these.

```ts
// finds `class Card extends PureComponent`
classes(p).that().extend('Component').should().notExist()
```

**Who is affected:** a file that Node reads as an ES module (`"type": "module"`, or `.mts`) and an `import()`, under `"module": "node16"` or `"nodenext"`. Under `bundler`, and in a CommonJS file, nothing changes. A rule that names the package, as `notImportFrom('react')`, was right before.
