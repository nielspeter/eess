---
'@nielspeter/eess-binding': none
---

eess-py's engine crate reads the facts of a Python module (plan 0686, task 11): its imports with
their context, its definitions, calls, changes of `__all__`, and the comments a rule reads. No
library links the crate yet (the seam takes it in task 23), so the library each platform package
ships, and its third-party notices, are unchanged.
