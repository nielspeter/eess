---
'eess-py': none
'@nielspeter/eess': none
'@nielspeter/eess-binding': none
---

A rule over `functions` in Python takes a predicate and a condition of the author's own (plan 0686, task 117):
`.that().satisfy(define_predicate("…", test))` and `.should().satisfy(define_condition("…", each(test, "…")))`, where `test`
answers `True` or `False` of one `Function`, or raises `CannotJudge("why")`. Whatever else it raises or answers refuses the
rule by name. `eess check` no longer exits 0 where what judges a rule calls `sys.exit(0)`. Nothing is published.
