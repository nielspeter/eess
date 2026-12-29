---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
---

**A rule that was refused is now judged.** A rule with a predicate or a condition of your own was refused as soon as your function reached a file in which a JSDoc name ends in a dot: `@see button-label.` with an ordinary sentence's full stop, `{@link button-label.}`, and the same after `@param` and `@extends` (bug 1132). React's own types hold such lines, so a predicate that follows imports was refused in nearly every project that uses React:

```
eess-native declined rule "…" (rule-kind-not-ported): the native view of …/@types/react/index.d.ts is not built: a dotted JSDoc @see name with no name after the dot
```

Your function now reads such a name as ts-morph does: a dotted name whose last part is missing. Nothing in your rule needs to change, and a rule that is judged for the first time may find what it was written to find. If you kept the walk from resolving installed packages because of this, you can take that out again. Of eess's own rules only `smells.duplicateBodies()` was refused for this, where such a comment stands inside a function's body; it is judged now.

**A finding you have accepted in a baseline can be reported once more.** Who is affected: a baseline written by 1.0.0 to 1.0.7 that holds a finding of `property()`, `expression()` or `comment()` in a file with one of these comments. You are likeliest to meet it through `agentGuardrails(p, { noStubs: true })` (the rule `preset/agent/no-stubs`) or `noStubComments()`, which are built of `comment()`. A check that was green can turn red by it, with nothing new in your code. Those versions built no tree of such a file, so they knew the finding by its message and not by where it stands, as they know it in every other file. It is known by where it stands now, as 0.16.0 knew it: a baseline from 0.16.0 that 1.0 no longer matched there matches again. Look at what is reported, then write the baseline again (`eess-ts baseline`).

**Some comments that were read before are read a little otherwise, as ts-morph reads them.** You can notice it only in a function of your own that compares the text or the position of a JSDoc tag, or of a name in one:

- An `@extends` or `@augments` tag runs to the next tag or the comment's end, as an `@param` tag does: the text of `/** @extends Base */`'s has the space at its end, and where the tag stands last in a comment of several lines its text runs over the line break, so `getEndLineNumber()` is one more.
- `@extends Base <string>` names the class `Base` with no type argument, and the name in `@see name.default` is `name.`, since a reserved word is no name there.
- `getPos()` of the text between a name and a `{@link}` (after `@param [name]` or `@see name`), and of a type after `@param [name]`, is where the spaces before it start: earlier by as many as stand there.

No line a node starts on changes.

**What a refusal says to do is true.** A rule refused for a file eess cannot read was reported as misconfigured, with "Fix the call to … in this rule file", though the rule had no fault (bug 1133). It now names the file and says what to do: mend it, where it has a syntax error; else the limit is eess's, and you can leave the file out of the rule's selection, or keep a function that follows imports to the project's own specifiers. The run fails as before.
