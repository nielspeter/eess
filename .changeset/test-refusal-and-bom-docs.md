---
'@nielspeter/eess-md': patch
'@nielspeter/eess': patch
---

A predicate's `test()` asked of an element eess-md cannot name (an element of a document's own lists,
such as `doc.sections`, or one whose selection holds another just like it) is refused, as in 1.0.0, and
the refusal now says what to write instead: put the predicate in the rule
(`sections(c).that().satisfy(p)`), or ask `test()` of an element a `select()` returned (bug 0696).
`Predicate.test()`'s doc says which elements such a predicate answers. The 1.0 migration page names
both, and files a change 1.0.0 left unnamed: in a document that opens with a byte order mark, every
offset of `doc.root`'s nodes counts the mark, one more than 0.22's (bug 0697).
