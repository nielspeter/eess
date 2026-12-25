---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py: in `be_free_of_cycles()` a read of a name through an import counts as an import of what it reads, made where the read stands
(bug 0979). `import lib.db.db` in a module of `lib.db` loads what it names, and `lib.db.db` read below it asks `lib` for a package that
is still running: Python refuses it as a circular import, and the rule was green. The finding names the read and its line. A read in a
function counts too, whether or not anything calls it, also where the import beside it asks nothing of a package that is still running;
`ignoring="deferred-imports"` leaves out both.
