---
'@nielspeter/eess-binding': none
---

eess-py's engine crate reads a Python module's scopes (plan 0686, tasks 17 to 19): the module,
class and function scopes, lambdas and generator expressions, and how each name in them resolves,
on Python 3.12 to 3.15, as CPython's `symtable` gives them; and what each call's and reference's
dotted name names through the binding in scope, or why it is not resolved. No library
links the crate yet, so the library each platform package ships is unchanged.
