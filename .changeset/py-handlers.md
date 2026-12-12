---
'@nielspeter/eess-binding': none
---

eess-py's engine crate reads a Python module's `except` handlers (plan 0686, task 15): each one's
type as written, whether it is broad, its body's shape, and whether it raises or calls. No library
links the crate yet, so the library each platform package ships is unchanged.
