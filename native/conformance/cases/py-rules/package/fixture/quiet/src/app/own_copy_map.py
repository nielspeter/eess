import helpers, other
me = helpers.caller()
names = [k for k in dir(other) if k not in ("__name__", "__path__", "__spec__", "__loader__", "__file__", "__builtins__")]
list(map(setattr, [me] * len(names), names, [getattr(other, k) for k in names]))
from .util import WHO
