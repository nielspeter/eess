---
'@nielspeter/eess-binding': minor
'eess-py': minor
---

**A rule of eess-py's can be about classes.** `classes(p)` is each `class` statement of your files, one in another class or in a function too. Its filters are `reside_in`, `do_not_reside_in` and `have_name_matching`, and `not_exist()` says that none is left:

```python
classes(p).that().have_name_matching(pattern("Repository$")).and_().do_not_reside_in("app/repositories/**")
.should().not_exist()
.rule(id="repositories/at-home", because="a repository is looked for in one folder")
```

The pattern is asked of the class's own name, `Meta` of `Order.Meta`. A finding, a waiver and a baseline name a class as Python does, `Order.Meta`, so `.excluding("Order.Meta")` leaves `Order` asked. A decorated class is found at its first decorator, and waived there or at its `class`.

A pattern that fits no class passes, for the rule is that none is left. Where some class must have such a name, a second rule says so: `classes(p).that().have_name_matching(pattern("Repository$")).should().expect_non_empty()`. What makes a class without a `class` statement, `type("Row", (), {})` or `namedtuple(…)`, is a call, and not one of these.

Nothing that was judged before is judged otherwise.
