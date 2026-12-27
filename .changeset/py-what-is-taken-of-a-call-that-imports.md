---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py reads what is taken of a call of `importlib.import_module` or `__import__`, with the module's name written
out, in the call's own expression, as a name of the module: `__import__("os").system()` is `os.system`. It was passed
over. A read of what is taken of any call of a dotted name is now an element that `references(p)` selects. Nothing
eess's Node packages ask of the library changes, and nothing is published.
