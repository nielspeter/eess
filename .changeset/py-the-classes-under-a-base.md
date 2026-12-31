---
'@nielspeter/eess-binding': minor
'eess-py': minor
---

**`extend` keeps the classes under a base.** `classes(p).that().extend("app.db.Model")` selects each class that has `app.db.Model` as a base, directly or through another class, whatever name a file gives it, and never the class itself. It takes one name or more:

```python
classes(p).that().extend("app.db.Model").and_().do_not_reside_in("app/models/**")
.should().not_exist()
.rule(id="models/at-home", because="a migration is written from one folder")
```

A base that cannot be followed fails the rule where the class it leads to might be the one you name: `Base = automap_base()` is a value, and no source says which class it is. That is said once, where the value is bound, with how many classes wait on it, two of them by name, and what to do: name `app.db.Base` too, or leave those classes out. A value that your class itself stands under is no question: `extend("app.db.Timestamped")` asks nothing of the `Base` in `class Timestamped(Base)`.

Where the name is a package's or Python's, what lies between is followed too: `extend("enum.Enum")` finds `class Status(models.TextChoices)` where Django is installed, and `extend("Exception")` finds `class Refused(ValueError)`. What Python's builtin and compiled classes extend is asked of the interpreter that runs the rules, once in a run and only for a rule with `extend`. A package that is not installed is one finding, which says so. `extend("object")` is refused.

With the packages installed, `have_type_hints()` no longer asks a hint of the members of an enumeration that a package defines, such as Django's `TextChoices`.

A name that names nothing fails the rule, and so do a module and a function; `expect_missing("vendor.Base")` declares a class of a package that no environment installs.
