---
'@nielspeter/eess-binding': none
---

eess-py's engine crate reads its facts as CPython's `ast` and `tokenize` give them, checked against
recorded cases (plan 0686, task 12): calls in source order, and an `elif TYPE_CHECKING:` body read as
a type-checking context. No library links the crate yet, so the library each platform package ships
is unchanged.
