---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py judges a project as its source is written, and no longer reports doubt about code that rewrites itself while it runs
(ADR-026, amended 2026-12-25). Three examples of what is passed over now, with no finding and no "not known": a module that sets
its own `__package__` by `globals()` or `setattr`, and every module that only might; the registering of a module under another name in
`sys.modules` (an import by that name is then "not known", for no file holds it); an import by a computed name (`importlib.import_module(name)`), as eess-ts says nothing of a computed `import()`.
Of a package's `__path__` only the two documented namespace forms are read (`pkgutil.extend_path`,
`pkg_resources.declare_namespace`). A name that is written out stays an import, a `fromlist` of names read as `from module import name`
(`__import__("x", globals(), locals(), [], 0)`), and is "not known" where the rest is not written. A rule that names what a module makes only as it runs finds no such name and fails; say so
with `.expect_missing(…)`. What is missing or left open by the source itself is said as before: a package that is not installed, a
file that does not parse, two bindings of one name, a `*` import of what is not read.
