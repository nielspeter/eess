---
'@nielspeter/eess-md': patch
'@nielspeter/eess-binding': patch
---

An anchor rule of your own whose `ids` answers no list, and a field's `split` that answers no list, no longer pass a rule (bug 1122).

**A check that was green can turn red, though you changed nothing.** Two functions you may have given eess-md were read as "not answered" when they answered a value of another kind, and the rule was then judged without them:

- `ids` of an anchor rule (`resolve({ anchorRule })`, `haveLiveTargets({ anchorRule })`; in Python `anchor_rule`): an answer that was `false`, `true`, `null`, nothing at all (a function that ends without a `return`), a text, a number or an object left every fragment judged by GitHub's ids instead of yours. A link that GitHub's rule accepts and your renderer does not was green. A list that held something other than texts was written out, so `[1, 2]` made a link to `#2` resolve.
- `split` of a field (`haveField({ split })`, in Python `have_field(split=…)`): an answer that was no list left the value unsplit. A value that satisfies `oneOf` as a whole passed, though one of its parts does not.

Who is affected: a rule file in Python or JavaScript whose function answers so; in TypeScript the compiler refuses these answers unless the value is typed `any`. In Python a number was already refused, by `author-function-answered-no-data`, and still is. The rule is now refused, naming the function, what it answered and what to answer:

```
eess-native declined rule "…" (value-not-data): `ids` of the mine anchor rule (`anchorRule`) answered `false` for the 2 headings of a.md. It answers a list of texts, one id for each heading, in order. An answer of another kind is not read as GitHub's ids, since the links would be judged by a rule their author did not write: correct the function.
```

What to write: `ids` answers a list of texts, one id for each heading, in order; `split` answers a list of texts, the values the one value holds. Nothing an honest answer means has changed: a list of another length than the headings is still the configuration error it was, and `split` answering `[]` is still a field with no value the rule can read. The engine before 1.0 threw for these answers, with one exception that is now refused too: an `ids` that answered a text of exactly as many letters as the document has headings, which it read as that many one-letter ids.
