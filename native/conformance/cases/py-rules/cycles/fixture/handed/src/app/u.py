from app import compat
from app.compat import import_module

import_module("app.db")
compat.importlib.import_module("app.db")
