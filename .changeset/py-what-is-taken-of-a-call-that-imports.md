---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py reads what is taken of a call of `importlib.import_module` or `__import__`, with the module's name written
out, in the call's own expression, as a name of the module: `__import__("os").system()` is `os.system`. It was passed
over. A read of what is taken of any call of a dotted name is now an element that `references(p)` selects. Where a `*`
import that is not read through may bind `__import__` or `import_module`, what is taken of the call, and of a name that is
given it, is said not to be known, as a builtin called in such a file is; and where the call writes the module's name and
not the rest, what is taken of it is not known, as the import is not to a rule of imports. Nothing eess's Node packages
ask of the library changes, and nothing is published.
