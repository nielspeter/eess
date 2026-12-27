---
'@nielspeter/eess-binding': none
---

eess-py's engine crate refuses the three forms Ruff's parser accepts and CPython refuses (plan 0686,
task 5): a bare `yield` followed by a comma, a `try` with an `else` and no `except`, and a star
pattern alone in parentheses, each with CPython's message and position. No library links the crate
yet (the seam takes it in task 23), so the library each platform package ships, and its third-party
notices, are unchanged.
