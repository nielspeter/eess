---
'@nielspeter/eess-binding': none
---

eess-py's engine crate reads the names a Python module reads (plan 0686, task 13): each name or
dotted name it loads, taken whole, as written and as its parts, with its line and column, as
CPython's `ast` gives them; an augmented assignment reads its target. No library links the crate yet, so the library each platform package ships is unchanged.
