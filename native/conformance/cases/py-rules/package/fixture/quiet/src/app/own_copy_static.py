import helpers, other
me = helpers.caller()
class R:
    @staticmethod
    def fill(self, to):
        for k, v in vars(self).items():
            if k not in ("__name__", "__path__", "__spec__", "__loader__", "__file__", "__builtins__"): setattr(to, k, v)
R.fill(other, me)
from .util import WHO
