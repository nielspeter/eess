---
'@nielspeter/eess-ts': major
---

**Breaking (@nielspeter/eess-ts):** rules are judged by eess's native engine, which
`@nielspeter/eess` loads from `@nielspeter/eess-binding`; the ts-morph engine is deleted. Verdicts,
findings and reports are the same as before.

- On a platform the release ships no library for, every rule fails with
  `eess-native found no native library it can use (no-binary-for-this-platform)`, naming the platform found and the
  platforms the release ships.
- A rule kind, option or view method the engine does not judge is refused by name, with what to do
  instead; nothing is judged another way.
- How often, and in what order, your own functions (predicates, matchers, `satisfy()`, `mapping()`)
  are called is not promised: the engine may ask one function over every element before the next,
  or call it once per distinct value. A pure function sees no difference; one that logs or counts its
  calls does. When several of them throw, the error reported may be another one.
- ts-morph stays a dependency, to hand you your own nodes and for TypeScript's checker, which
  answers the type reads. `picomatch` is no longer a dependency.
