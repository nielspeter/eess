---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
---

**A rule that was refused is now judged.** A rule with a predicate or a condition of your own was refused as soon as your function reached a file in which a JSDoc name ends in a dot: `@see button-label.` with an ordinary sentence's full stop, `{@link button-label.}`, and the same after `@param` and `@extends` (bug 1132). React's own types hold such lines, so a predicate that follows imports was refused in nearly every project that uses React:

```
eess-native declined rule "…" (rule-kind-not-ported): the native view of …/@types/react/index.d.ts is not built: a dotted JSDoc @see name with no name after the dot
```

Your function now reads such a name as ts-morph does: a dotted name whose last part is missing. Nothing in your rule needs to change, and a rule that is judged for the first time may find what it was written to find. If you kept the walk from resolving installed packages because of this, you can take that out again, but for one thing: a walk that follows `next`'s own types is still refused, for another form (bug 1134). Rules made of eess's own predicates and conditions alone were never refused for this.

**What a refusal says to do is true.** A rule refused for a file eess cannot read was reported as misconfigured, with "Fix the call to … in this rule file", though the rule had no fault (bug 1133). It now says that the limit is eess's, names the file, and says what to do meanwhile: keep the function from that file, for example by resolving only the project's own specifiers. The run fails as before.
