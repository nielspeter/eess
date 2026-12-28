---
'@nielspeter/eess-md': patch
'@nielspeter/eess-binding': patch
---

`haveTableRowsSatisfying` (Python: `have_table_rows_satisfying`) with a `row` function of your own: two faults mended (bugs 1111 and 1112).

**A check that was green can turn red, though you changed nothing.** A `row` function that answered anything but a list made every row pass: `false`, `true`, `null`, a text, an object, and in JavaScript a number or nothing at all (a function that ends without a `return`), in Python `False`, `True`, `None`, a text or a dict. The rule examined its documents, found nothing and was green, whatever the rows held. Who is affected: a rule file in Python or JavaScript whose `row` answers so, most likely one written as a test that answers true or false, as the function given to `each()` does. In TypeScript the compiler refuses these answers unless the value is typed `any`. The rule is now refused, naming what was answered, of which row, and what to answer:

```
eess-native declined rule "…" (value-not-data): have_table_rows_satisfying()'s `row` answered `False` for row 1 of the table in notes/001.md. It answers a list of texts, one for each fault of the row, and an empty list for a row that is as it should be. An answer of another kind is not read as no fault, since the row would pass without having been judged: correct the function.
```

What to write: `row` answers a list of texts, one for each thing wrong with the row, and `[]` for a row that is as it should be (in Python a tuple does too). That has not changed: `[]` is still a good row, and each text is still a finding at the row. A list that holds anything but texts (`[1]`, `[null]`) is refused too; before, each such member became a finding whose message was the value written out, so that rule was already red. The engine before 1.0 threw a `TypeError` for an answer that was no list. In Python a `row` that answers a number is refused as before, by `author-function-answered-no-data`.

**A rule that was refused is now judged.** With a `row` function the rule was refused as soon as the tables it judged held more than 16 rows between them: `(rule-kind-not-ported): a hand-written function whose arguments did not settle in 16 rounds`. The engine asked your function about one row for each time it read the rule, and stopped after 16. It now asks about every row at once, so the number of rows no longer matters. Nothing in your rule needs to change.
