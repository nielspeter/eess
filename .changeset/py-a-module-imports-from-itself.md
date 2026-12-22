---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py: a module that imports a name from itself (`from .util import X` in `util.py`) has only what it bound on every way to that line. A module that cannot be imported, for the name was bound above only under a condition, passed `onlyImport`, and so did what imports from it (bug 0851).
