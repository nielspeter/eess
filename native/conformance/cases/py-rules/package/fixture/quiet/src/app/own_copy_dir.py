import helpers, other
me = helpers.caller()
for k in dir(other):
    if k not in ("__name__", "__path__", "__spec__", "__loader__"): setattr(me, k, getattr(other, k))
from .util import WHO
