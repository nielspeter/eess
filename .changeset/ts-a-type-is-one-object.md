---
'@nielspeter/eess-ts': patch
---

**Two reads of one type are one object again.** In a predicate or condition of your own, `a.getType() === b.getType()` was false from 1.0.0 to 1.0.7 for two variables of one class, and even for one variable asked twice (bug 1146). It is true now, as in 0.16.0: also for a return type, a base type, an array's element, a union's member and a type kept in a `Set`.

**A check that was green can turn red**, and one that was red without cause can turn green. Who is affected: a rule of your own that compares types with `===` or keeps them in a `Set` or as a `Map` key. Two object types written alike (`{ a: number }` twice) are two types in TypeScript itself, as they were in 0.16.0: compare those by `getText()`. So is a type reached from a file eess builds no view of (bug 1148; most often a JavaScript file with a `@typedef` in a comment): there too, compare `getText()`.
