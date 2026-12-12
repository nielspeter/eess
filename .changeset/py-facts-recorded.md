---
'@nielspeter/eess-binding': none
---

eess-py's engine crate reads its facts as CPython does, checked against cases recorded from CPython
(plan 0686, task 12): qualnames as CPython compiles them, `in_class` by the class's scope, each
imported name on its own line, CPython's `type: ignore`, calls in source order, an
`elif TYPE_CHECKING:` body as a type-checking context, and a change of `__all__` it does not read
kept as such. No library links the crate yet, so the library each platform package ships
is unchanged.
