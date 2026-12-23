import helpers, other
me = helpers.caller()
def names(): return [k for k in dir(other) if k not in ("__name__", "__path__", "__spec__", "__loader__", "__file__", "__builtins__")]
def fill(to):
    for k in names(): setattr(to, k, getattr(other, k))
fill(me)
from .util import WHO
