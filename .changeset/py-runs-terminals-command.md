---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py judges a project's runs of pytest in one request, each file with the roots of its own run, in one
receipt that carries how the caller said its tests run (plan 0686, task 97); a rule's `.check()`, `.warn()`
and `.violations()` are the kernel's terminals, `.check()` raising an `AssertionError` with the kernel's
report, a project's rules sharing one engine handle that reads the project once (task 56); and
`eess check <rules.py>` judges a rule file's `RULES` (task 57). The native library gains what eess-py's
Python package asks of it; nothing that eess's Node packages ask changes, and nothing is published.
