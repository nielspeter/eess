---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py: `from facade import plugin`, where `facade` has the name only by a `*` over a package that imports a module of its own which may not be there (the package sets its own `__path__`), is not known, and nothing where the module is not there. It passed `onlyImport` while Python raised `ImportError` (bug 0854).
