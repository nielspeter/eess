import helpers, other
me = helpers.caller()
import inspect
for k, v in inspect.getmembers(other):
    if k not in ("__name__", "__path__", "__spec__", "__loader__", "__file__", "__builtins__"): setattr(me, k, v)
from .util import WHO
