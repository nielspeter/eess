---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
---

**A rule that was refused is now judged.** A rule with a predicate, a condition or a matcher of your own was refused as soon as it read a file, or your function reached one, that holds one of these (bug 1134). So was `smells.duplicateBodies()` over a function whose body holds one:

- a name before a backtick or a quote in a JSDoc comment: ``{@link KeyObject `KeyObject`}``, ``@param [url] `HTTP` status``, `@see KeyObject's own words`
- a name in braces or with a member after `@see`: `@see {visitNode}`, `@see KeyObject#export`
- an accessor in an interface or an object type: `interface A { get a(): string }`

The types of `next` and `@types/node` hold the first, so a predicate that follows every import was refused in a project that imports `next` or `next/server`. Every declaration file of `next`, `@types/react`, `@types/react-dom` and `@types/node`, and every one of TypeScript's but `lib.dom.d.ts`, is now read as ts-morph reads it. Nothing in your rule needs to change, and a rule that is judged for the first time may find what it was written to find.

**A finding you have accepted in a baseline can be reported once more.** Who is affected: a baseline written by 1.0.0 to 1.0.7 that holds a finding of `property()`, `expression()` or `comment()` in a file with one of the forms above. You are likeliest to meet it through `agentGuardrails(p, { noStubs: true })` (the rule `preset/agent/no-stubs`) or `noStubComments()`, which are built of `comment()`. A check that was green can turn red by it, with nothing new in your code. Those versions built no tree of such a file, so they knew the finding by its message and not by where it stands, as they know it in every other file. It is known by where it stands now, as 0.16.0 knew it: a baseline from 0.16.0 that 1.0 no longer matched there matches again. Look at what is reported, then write the baseline again (`eess-ts baseline`).

**Some comments that were read before are read otherwise, as ts-morph reads them.** You can notice it only in a function of your own that reads the nodes of a comment:

- The JSDoc comment of a named member of a tuple, on a line of its own before the member, was missing: `getDescendants()` and the member's own children now hold it.

  ```ts
  type Row = [
    /** the first */
    first: string,
  ]
  ```

- The empty text between two links starts where the second link does, so `getStartLineNumber()` changes where they stand on different lines.
- A reserved word is no name: the name in `@see class` and `@see this.name` is empty, and so is the member's in `{@link Foo#default}`.
- The name in `@param label.text[]` ends after the `[]`, and a member of a parameter (`@param {Object} opts` with `@param [opts.flip]` after it) ends where its text does, not at the end of the comment. `getPos()` of each part of `@template [T = string]` is before its spaces.

A comment with `@typedef`, `@callback`, `@overload` or `@import` still refuses such a rule (bug 1140). Where `smells.duplicateBodies()` is refused for one, the finding now says that the limit is eess's and to leave the file out, not to fix the call.
