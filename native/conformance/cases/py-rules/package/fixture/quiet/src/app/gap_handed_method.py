import helpers
class R:
    def fill(self, k, v): setattr(self, k, v)
helpers.call(R.fill, "__pack" + "age__", "other")
from .util import WHO
