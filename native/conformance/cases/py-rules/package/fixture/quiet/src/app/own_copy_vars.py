import helpers, other
me = helpers.caller()
for k, v in vars(other).items():
    if k == k.lower() and k not in ("__name__", "__path__", "__spec__", "__loader__"): setattr(me, k, v)
from .util import WHO
