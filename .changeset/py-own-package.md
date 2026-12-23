---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py: a module that sets attributes by a computed name (`setattr(self, name, value)`) is no longer taken
for one that may set its own `__package__` (bug 0933), so its relative imports are known. It stays not known
where the module works on its own names (`globals()`, `exec`, a frame, `sys.modules`), copies names from
another thing in one function, or where the project spells `__package__`. What may pass is written in
`docs/python.md` and with the three conditions (bug 0947).
