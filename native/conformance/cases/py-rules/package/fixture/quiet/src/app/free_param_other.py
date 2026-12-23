def fill(o, k, v): setattr(o, k, v)
class R: ...
fill(R, "__pack" + "age__", "other")
from .util import WHO
