---
'@nielspeter/eess-binding': none
---

eess-py's engine crate reads a Python module's scopes (plan 0686, task 17): the module, class and
function scopes and how each name in them resolves, as CPython's `symtable` gives them. No library
links the crate yet, so the library each platform package ships is unchanged.
