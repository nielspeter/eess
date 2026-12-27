import pkgutil
from importlib import import_module

NAME = "app.db"

import_module(NAME)
import_module(".db", "app")
import_module("app." + "db")
import_module("not a name")
__builtins__.__import__("app.db")
pkgutil.resolve_name("app.db")
