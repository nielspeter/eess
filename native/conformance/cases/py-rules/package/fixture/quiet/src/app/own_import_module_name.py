import importlib
setattr(importlib.import_module(name=__name__), "__pack" + "age__", "other")
from .util import WHO
