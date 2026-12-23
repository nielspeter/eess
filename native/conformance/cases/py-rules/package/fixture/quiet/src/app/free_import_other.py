import importlib
m = importlib.import_module("helpers")
setattr(m, "__pack" + "age__", "other")
from .util import WHO
