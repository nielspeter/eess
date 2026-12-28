---
'@nielspeter/eess': patch
'@nielspeter/eess-binding': patch
---

`correspondence()` no longer passes an element over when a function you gave `preserveRelations()` answers a
value of another kind than its type says (bugs 1076 and 1077). In every release since 1.0.0 a `left` that answered a text,
`null`, `undefined`, a number or any other value that is no array was read as "related to nothing": nothing was
compared for that element and the rule was green. The engine before 1.0 reported the relation, or threw. A
`right` that answered so was read the same way, which made a finding of a relation its side has.

TypeScript's types forbid each of these answers, so a typed rule file reaches them only where the answer is
typed `any` (`JSON.parse`, an untyped import) or, for `null` and `undefined`, where `strictNullChecks` is off.
A rule file in JavaScript reaches all of them.

**A check that was green can turn red, though you changed nothing.** The rule is now refused, naming what was
answered and what the function answers:

```
eess-native declined rule "docs/related" (value-not-data): relations that are not a list: the text "x". In a correspondence, each function of `preserveRelations()` answers a list of texts for each element, an empty one for an element related to nothing. An answer of another kind is not read as none, since the rule would be judged without what it was asked of: correct the function.
```

What to write: a list of texts, `[]` for an element related to nothing. A text is not read as its letters, nor
as one relation; a `Set` is not read as its members; a list that holds anything but texts is refused too.
What an honest answer means has not changed: `[]` is still an element related to nothing, and a `matchBy` is
still read by its truth, so one that answers `'yes'` or `0` matches or does not as before.

One more answer is refused, and here eess differs on purpose from the engine before 1.0, which read it as "no
match": a `matchBy` that answers nothing, `undefined` or `null`. A function that ends without a `return` for the pairs that do not match
has not said "no match"; read so, a rule whose only check is `preserveRelations()` compared nothing and was green.
Write `return false`.

A `keyBy` that answers no text was refused already, under a reason that named the wrong thing
(`rule-kind-not-ported`); it is `value-not-data` now, with what a key is. In the engine, a host that answers
the kernel's question whether a pair matches with anything but `true` or `false` is refused the same way,
where it was read as "no match"; no rule written in TypeScript or in Python reached that.
