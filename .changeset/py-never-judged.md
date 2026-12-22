---
'eess-py': none
---

A rule that its own text shows nothing can judge fails on that line (bug 0873), with a `TypeError` that says what to
write, under pytest, unittest and `eess check` alike: `modules(p).should().not_import(x)` with no `.check()`, or with a
`.check` that is not called, and a name for a rule that its function does no more with than that. It is no proof that
every rule is judged: one given a second name, put in a list or returned, and then never judged, is not told of, nor is
`rule.check` without its parentheses where the rule was made elsewhere (bug 0891). Nothing is published.
