import helpers, other
me = helpers.caller()
list(map(lambda k: setattr(me, k, getattr(other, k)) if k not in ("__name__", "__path__", "__spec__", "__loader__", "__file__", "__builtins__") else None, dir(other)))
from .util import WHO
