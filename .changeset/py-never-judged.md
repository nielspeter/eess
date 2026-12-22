---
'eess-py': none
---

A rule that is written and never judged fails where it is written (bug 0873): `modules(p).should().not_import(x)` with
no `.check()`, `rule.check` with no parentheses, or a name for the rule that its function never uses, raises a
`TypeError` that says what to write, under pytest, unittest and `eess check` alike. A rule handed to a function, a list
or a `return` is not told of. Nothing is published.
