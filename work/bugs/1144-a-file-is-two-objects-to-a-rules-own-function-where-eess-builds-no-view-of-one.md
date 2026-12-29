# Bug 1144: a file is two objects to a rule's own function, where eess builds no view of one of the files it is handed

## Status

- **State:** Draft. Reproduced through the public door on `@nielspeter/eess-ts` 1.0.7 as released and on this tree; 0.16.0 judges the same rule right.
- **Severity:** High. **A false green, in released code**, and one the engine before 1.0 did not have: a rule that finds a breach passes, and nothing in the run says why.
- **Origin:** self-found · the design of [bug 1140](./1140-one-jsdoc-typedef-callback-overload-or-import-refuses-every-rule-whose-own-function-reaches-the-file.md), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

The rule "no file imports a file that another one imports". `a.js` and `b.js` both import `p.js`.

```js
const led = new Set()
const again = definePredicate('import a file another one imports', (f) => {
  const to = f.getImportDeclarations()[0]?.getModuleSpecifierSourceFile()
  const seen = to !== undefined && led.has(to)
  if (to) led.add(to)
  return seen
})
export default [modules(p).that().satisfy(again).should().notExist().rule({ id: 'one-importer' })]
```

| `b.js` opens with            | 0.16.0      | 1.0.7                  |
| ---------------------------- | ----------- | ---------------------- |
| nothing                      | red, `b.js` | red, `b.js`            |
| `/** @typedef {string} T */` | red, `b.js` | **`✓ … 0 failing`, 0** |

## Root cause

eess builds its own view of a file and hands its nodes to the author's function. Where it builds none (a form its walk refuses
by name), it hands ts-morph's own tree of that file instead (finding 4923; ADR-025's amendment of 2026-12-15). Every other
element of the same rule stays eess's view. A file both lead to is then two objects, ts-morph's and eess's, and `===`, a `Set`
or a `Map` keyed by a node tells them apart, in silence.

A walk that starts afresh for each element stays in one tree. What is wrong is a function that keeps nodes from one element
to the next, or two functions of one rule that share them.

## Fix

Not built.

## Verification

- [ ] Red test written first, through the public door: the rule above, by a predicate, a condition and a matcher, and across two functions of one rule.
- [ ] A file a walk reaches after the first call is one object too, or refused by name.
- [ ] A rule with no such file is judged as before, with no extra read.

Deferred: none
