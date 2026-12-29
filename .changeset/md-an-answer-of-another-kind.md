---
'@nielspeter/eess-md': patch
'@nielspeter/eess-binding': patch
---

Your own anchor rule is read wherever you give it, and an anchor rule or a field's `split` whose function answers no list of texts no longer passes a rule (bugs 1122, 1136 and 1137).

**A check that was green can turn red, though you changed nothing.**

**Judged by your own anchor rule now, not by GitHub's:** `mentions(c, { pattern, resolve: { anchorRule } })` (in Python `mentions(c, pattern=…, resolve={"anchor_rule": …})`). A predicate, a condition or a `select()` over a mention's `link.target.fragment` was handed what GitHub's ids make of the link, whatever your `ids` answered, though your function was right. A link that your renderer breaks was `found`. It is now what `links(c).should().resolve({ anchorRule })` says of the same link. Who is affected: a rule over `mentions()` that gives `resolve` an anchor rule and reads the fragment. Nothing in your rule needs to change; a finding that appears is a link your anchor rule does not make.

Two things follow there. An `ids` that answers another number of ids than the document has headings now ends the rule in the configuration error `links()` gives (`anchors: the mine rule gave 1 ids for the 2 headings of a.md; …`), where `mentions()` said nothing before. And a finding can disappear: a link to an HTML anchor that your `keepsHtmlAnchor` keeps, or to one of your `aliases`, was handed to your function as broken, and is `found` now.

**Refused now, where the answer was passed over:**

- `ids` of an anchor rule (`resolve({ anchorRule })`, `haveLiveTargets({ anchorRule })`, `mentions({ resolve: { anchorRule } })`): an answer that was `false`, `true`, `null`, nothing at all (a function that ends without a `return`), a text, a number or an object left every fragment judged by GitHub's ids instead of yours. A link that GitHub's rule accepts and your renderer does not was green. A list that held something other than texts was written out, so `[1, 2]` made a link to `#2` resolve.
- `aliases` of an anchor rule: a list that held something other than texts was written out, so `[1]` made a link to `#1` resolve. An answer that was no list was read as no alias, so a link to the alias was a finding that did not say why. `null` and nothing at all are still no alias.
- `split` of a field (`haveField({ split })`, in Python `have_field(split=…)`): an answer that was no list left the value unsplit. A value that satisfies `oneOf` as a whole passed, though one of its parts does not.

Who is affected: a rule file in Python or JavaScript whose function answers so; in TypeScript the compiler refuses these answers unless the value is typed `any`. In Python a number was already refused, by `author-function-answered-no-data`, and still is. The rule is now refused, naming the function, what it answered and what to answer:

```
eess-native declined rule "…" (value-not-data): `ids` of the mine anchor rule (`anchorRule`) answered `false` for the 2 headings of a.md. It answers a list of texts, one id for each heading, in order. An answer of another kind is not read as GitHub's ids, since the links would be judged by a rule their author did not write: correct the function.
```

What to write: `ids` answers a list of texts, one id for each heading, in order, with `''` for a heading your renderer gives no id; `aliases` answers a list of texts, the other fragments the id answers to, and `[]` for none; `split` answers a list of texts, the values the one value holds. Nothing an honest answer means to `links()` or `haveField()` has changed: a list of another length than the headings is still the configuration error it was, and `split` answering `[]` is still a field with no value the rule can read.

The engine before 1.0 threw for most of these answers. It judged three kinds that are refused now. A text was read letter by letter, by `aliases` always and by `ids` where it had as many letters as the document has headings. A `Set` that `aliases` answered was read as a list: spread it, `[...set]`. And a list that held a member that is no text, such as `['a', null]`, threw only where a link missed: where every link hit an id or an alias that is a text the rule was green, before 1.0 and since.
