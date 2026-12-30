---
'eess-py': minor
'@nielspeter/eess-binding': minor
---

**A check that was green can turn red: a module that `pytest_plugins` names is an import** (bug 0775). pytest imports each module that a `conftest.py`, a test module or a plugin names there, and eess-py saw none of them. So `not_import(files("shop/**"))` over `billing/` passed a `billing/tests/conftest.py` with

```python
pytest_plugins = ["shop.fixtures"]
```

It fails now, at that line, and so do `only_import` and `be_free_of_cycles`. One text (`"shop.fixtures,shop.db"`) is read, and a list or a tuple of texts. pytest's own short names are its own modules: `"pytester"` is `_pytest.pytester`, third-party. A list of which any part is computed is passed over whole, as every import by a computed name is.

**Who is affected:** 23 of 314 real projects say `pytest_plugins`. `git grep -n pytest_plugins` finds yours. Of the 14 we could judge as they lie, 11 get new findings: 5 from a rule that forbids their own test folders, and 7 a name that is "not known" because its package is not installed or its source folder is not given.

**What may be "not known":** a name that is no module's but one that an installed plugin registers with pytest, such as `helpers_namespace`. Take it out of the list, for pytest loads every installed plugin by itself. If your project turns that off (`PYTEST_DISABLE_PLUGIN_AUTOLOAD` or `--disable-plugin-autoload`), write the plugin's module in its place. To a rule against cycles these are imports made later, so `ignoring="deferred-imports"` leaves them out.
