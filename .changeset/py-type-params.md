---
'@nielspeter/eess-binding': none
---

eess-py's engine crate reads type parameters and `type` aliases (plan 0686, task 16): each
definition's type parameters, and each `type` statement, with their kinds, bounds and defaults as
written. No library links the crate yet, so the library each platform package ships is unchanged.
