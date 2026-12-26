import importlib
from importlib import import_module

PACKAGE, LEVEL = "app", 0

__import__("app.db", globals(), locals(), [], 0)
__import__("app.db", fromlist=["connect"])
import_module("app.db", None)
import_module(name="app.db")
importlib.__import__("app.db", {})
import_module(".db", "app")
import_module(".db", PACKAGE)
__import__("app.db", globals(), locals(), [], LEVEL)
import_module(PACKAGE + ".db", None)
