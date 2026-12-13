---
'@nielspeter/eess-binding': none
---

eess-py's engine crate reads a Python module's scopes (plan 0686, tasks 17 to 19): the module,
class and function scopes, lambdas and generator expressions, and how each name in them resolves,
as CPython's `symtable` gives them on the Python 3.12 to 3.15 cases recorded; how CPython's compiled
code looks up the first name of each call and reference; and what its dotted name names through
the binding that lookup reads, what binds it and the imports that do, or why it is not resolved. No library links the crate yet, so the
library each platform package ships is unchanged.
