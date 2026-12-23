import importlib
m = importlib.import_module("app.gap_import_text")
setattr(m, "__pack" + "age__", "other")
from .util import WHO
