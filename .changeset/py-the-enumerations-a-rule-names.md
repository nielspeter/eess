---
'@nielspeter/eess-binding': minor
'eess-py': minor
---

**`have_type_hints()` takes the names of enumerations that are not installed.** The members of an enumeration have no type hint, and a type checker refuses one there. For a class of a package, `TextChoices` of Django for one, eess-py reads the package. Where the rules run without it, each such member was found. The rule can now name the class:

```python
variables(p).that().are_class_fields().should().have_type_hints(enumerations=["django.db.models.TextChoices"])
```

The members of every class under it are not asked, and the run says for how many of them it takes the rule at its word. A name that a call gives is still found, but for `enum.auto()` and `enum.member()`.

The name itself is checked. Where its package is installed, a class that does not extend `enum.Enum` fails the rule. So do a class of your own project, a name that no file imports, and one that an installed package does not have. Where the package is not installed, a wrong name cannot be told: run the rule once where it is.

`StrEnum` of `strenum` and of `backports.strenum` needs no name: the fallback under `if sys.version_info >= (3, 11)` is no longer red.
