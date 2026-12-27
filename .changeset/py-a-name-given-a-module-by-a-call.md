---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py reads a name that is given what `importlib.import_module` or `__import__` returns, with the module's name
written out, as the module, as `import m as k` binds it: `k = importlib.import_module("os")`, then `k.getenv()`, is
`os.getenv`. It was passed over. What is handed on, returned or stored is not followed. Nothing eess's Node packages ask
of the library changes, and nothing is published.
