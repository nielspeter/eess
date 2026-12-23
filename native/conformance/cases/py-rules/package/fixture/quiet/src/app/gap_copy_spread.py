import helpers, other
me = helpers.caller()
def fill(to, **k):
    for n, v in k.items(): setattr(to, n, v)
fill(me, **{k: v for k, v in vars(other).items() if k not in ("__name__", "__path__", "__spec__", "__loader__", "__file__", "__builtins__")})
from .util import WHO
