class R:
    def fill(self, k, v): setattr(self, k, v)
import helpers
Q = R
Q.fill(helpers.caller(), "__pack" + "age__", "other")
from .util import WHO
