class R: ...
r = R()
setattr(r, "__pack" + "age__", "other")
from .util import WHO
