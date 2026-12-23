import helpers, other
me = helpers.caller()
class R:
    def fill(self, to):
        self = other
        for k, v in vars(self).items():
            if k not in ("__name__", "__path__", "__spec__", "__loader__", "__file__", "__builtins__"): setattr(to, k, v)
R().fill(me)
from .util import WHO
