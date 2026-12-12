---
'@nielspeter/eess-md': major
---

A table inside a list item or a blockquote is one of the document's tables (bug 0292): `doc.tables`, `rows()`, `matchTableRows`, `haveTable`, `haveTableRowsSatisfying`, `adrEnforcement` and eess-crossvalidate's ADR table lookup now read it, under the headings open where its container is. Before, its rows reached no rule, so a broken citation in a quoted Enforcement table passed. The top-level tables come first, so a reader that takes the first matching table takes a top-level one where one matches. Expect findings on rows of such tables, and an ADR whose only Enforcement table is quoted no longer reported as having none.
