---
'@nielspeter/eess-binding': patch
'@nielspeter/eess': patch
'@nielspeter/eess-ts': patch
---

**eess-ts 1.0.0 to 1.1.0 read `*` as a name on the engine that came with kernel 1.1.1** (bug 1170). You have that pair if you installed or updated another eess package, or have no lockfile: every eess-ts of version 1 takes the newest kernel of version 1, and the kernel brings its engine.

Who is affected: a project with an eess-ts before 1.2.0, a rule with a function of your own that reads the names of an `@import` in a comment, and such an `@import` written over several lines:

```js
/**
 * @import {
 *   Allowed,
 *   Forbidden
 * } from './types.js'
 */
```

`getName()` of each of the two answered `*`, so a rule that looks for `Forbidden` found nothing and passed. It answers the name again, and **a check that was green can turn red**.

Two answers stay wrong there, both about an `@import` in a comment and both right in eess-ts 1.2.0 and later: `isTypeOnly()` of its import clause answers false, and a name written as a string (`{ 'a b' as x }`) comes with its quotes. Upgrade eess-ts if a rule of yours reads one of them.

If you have eess-ts 1.2.0 with this engine: a function that walks the tokens of such an `@import` finds the `*` at the start of a line inside a name as a comment, `MultiLineCommentTrivia`, where it was an `AsteriskToken`. From the next eess-ts on it is an `AsteriskToken` again.
