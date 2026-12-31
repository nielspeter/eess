---
'@nielspeter/eess-binding': minor
'eess-py': minor
---

**`extend` and `have_name_matching` are conditions too.** After `should()` they ask of each class what they select it by before it:

```python
classes(p).that().reside_in("app/stores/**").and_().do_not_reside_in("app/stores/base.py")
.should().extend("app.stores.base.Store").and_should().have_name_matching(pattern("Store$"))
.rule(id="stores/one-base", because="whoever holds a store calls what `Store` has")
```

A class that does not extend the name, at any depth, is a finding at its `class` statement, and so is one whose own name the pattern is not found in. The base itself does not extend itself: leave it out of what the rule selects. A base that nothing says the class of is one finding with how many classes wait on it, as it is where `extend` selects.
