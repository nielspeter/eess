---
'@nielspeter/eess-binding': none
---

eess-py's engine crate reads a Python module's variables (plan 0686, task 14): each name an
assignment outside any function binds, with its qualname, its annotation as written, whether it has a
value and whether it is a class field. No library links the crate yet, so the library each platform
package ships is unchanged.
