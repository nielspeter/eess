---
'@nielspeter/eess-binding': none
'eess-py': none
---

`.expect_missing("MySQLdb")` may now name an import that nothing holds, and not only a name of a target. Declared, such an
import passes `not_import(modules_named(…))` of other names, `not_import(stdlib())`, and `only_import(modules_named(…))`
that allows the name; it is a finding, which says that it rests on the declaration, under `not_import(third_party())` and
under `only_import` of anything else; and it stays "not known" under `not_import(files(…))` and
`only_import(third_party())`, where a pass would rest on what eess-py cannot see. `from m import x` of a declared `m` is
judged by `m.x` too. Only a name whose first part nothing holds can be declared: a declaration of what a package that is
installed gives (`six.moves.urllib`), of a name a file of the project bears, of a name that has a module, or of a name no
import of the modules selected has, is a finding of the rule itself that nothing lowers, and it settles nothing. A rule that
passes an import by a declaration says so beside its verdict, with a count.

A declared name that is a target of the rule is now asked more than whether a file is found as it, and each is a finding of
the rule itself where such a rule passed before. Where a file of the project would be the name under a folder that is no
root (`lib/gone.py` for `gone`, `other/app/legacy.py` for `app.legacy`), it is contradicted: give the folder as a root.
Where a folder with no Python in it has the name (`config/` at a root), it has expired, for Python imports such a folder:
correct the name or take the target out. Where it lies under a package that extends its own `__path__`, it cannot be
declared, and the target stays not known. A target under a package that is found and that nothing bears may be declared
as before. In `--format json` a rule's entry in `rules` carries `declaredMissing`, a count by name, where a condition let an
import by on a declaration.
