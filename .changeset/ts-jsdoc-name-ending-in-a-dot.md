---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
---

**A rule that was refused is now judged.** A rule with a predicate or a condition of your own was refused as soon as your function reached a file in which a JSDoc name ends in a dot: `@see button-label.` with an ordinary sentence's full stop, `{@link button-label.}`, and the same after `@param` and `@extends` (bug 1132). React's own types hold such lines, so a predicate that follows imports was refused in nearly every project that uses React:

```
eess-native declined rule "…" (rule-kind-not-ported): the native view of …/@types/react/index.d.ts is not built: a dotted JSDoc @see name with no name after the dot
```

Your function now reads such a name as ts-morph does: a dotted name whose last part is missing. Nothing in your rule needs to change, and a rule that is judged for the first time may find what it was written to find. If you kept the walk from resolving installed packages because of this, you can take that out again, but for one thing: a walk that follows `next`'s own types is still refused, for another form (bug 1134). Rules made of eess's own predicates and conditions alone were never refused for this.

**Some comments that were read before are read a little otherwise, as ts-morph reads them.** You can notice it only in a function of your own that compares the text or the position of a JSDoc tag, or of a name in one: the text of `/** @extends Base */`'s tag now has the space at its end, as an `@param` tag's has; `@extends Base <string>` names the class `Base` with no type argument; the name in `@see name.default` is `name.`, since a reserved word is no name there; and `getPos()` of the text after an `@see` name, or of a type after `@param [name]`, is one earlier. No line number changes.

**What a refusal says to do is true.** A rule refused for a file eess cannot read was reported as misconfigured, with "Fix the call to … in this rule file", though the rule had no fault (bug 1133). It now names the file and says what to do: mend it, where it has a syntax error; else the limit is eess's, and you can leave the file out of the rule's selection, or keep a function that follows imports to the project's own specifiers. The run fails as before.
