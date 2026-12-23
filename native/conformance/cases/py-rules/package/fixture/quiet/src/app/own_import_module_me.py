import importlib
me = importlib.import_module(__name__)
setattr(me, "__pack" + "age__", "other")
from .util import WHO
