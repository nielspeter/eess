---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
---

**A JavaScript project that writes its types in comments is read.** One `@typedef`, `@callback`, `@overload` or `@import` in a file refused every rule with a predicate, a condition or a matcher of your own that read the file, or that reached it from another one, and `smells.duplicateBodies()` over a function whose body holds one (bug 1140). They are read now as ts-morph reads them, and so are:

- every type JSDoc has: `{value is Shape}`, `{string|*}`, `{Shape | function(string): Shape}`, `{Mark~options}`, `{module:name/path}`, a type on the line after its brace
- a tag with no braces or with a piece missing: `@type Shape`, `@this Shape`, `@enum`, `` @see `area()` ``, `@param {string}` with no name

Nothing in your rule needs to change. Of the 419 installed JavaScript files that were refused where we counted, 412 are read.

**A check that was green can turn red.** Who is affected:

- A rule of your own that was refused, or that you kept away from such files: it is judged there for the first time, and may find what it was written to find.
- A rule of your own that keeps a file, a class or a type from one call to the next, in a project with such a file. What it reached from that file was another object than elsewhere, so it could pass over what it forbids (bug 1148). It finds it now.
- **A finding you have accepted in a baseline can be reported once more**: one of `property()`, `expression()` or `comment()`, in a file with one of these comments, in a baseline written by 1.0.0 to 1.1.0. You are likeliest to meet it through `agentGuardrails(p, { noStubs: true })` (the rule `preset/agent/no-stubs`) or `noStubComments()`, which are built of `comment()`. Those versions knew such a finding by its message and not by where it stands. A baseline from 0.16.0 matches. Look at what is reported, then write the baseline again (`eess-ts baseline`).

**Still refused, by name**, and rare: a `//` comment or an expression inside a type, a quote in a type that nothing closes, the word `@import` in prose (as in TypeScript's own `lib.dom.d.ts`), `@template [T]` with no default. The finding names the file and the form.

In a function of your own that reads nodes: a string or a template in a comment answers `getLiteralText()`, which was refused, and `getName()` of an import or export specifier named by a string (`import { 'a b' as c }`) is `a b` without its quotes, as ts-morph has it.
