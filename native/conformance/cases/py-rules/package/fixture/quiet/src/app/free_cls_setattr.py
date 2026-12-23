class R:
    @classmethod
    def fill(cls, n, v): setattr(cls, n, v)
R.fill("__pack" + "age__", "other")
from .util import WHO
