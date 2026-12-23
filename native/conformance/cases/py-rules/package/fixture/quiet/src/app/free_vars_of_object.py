class R: ...
r = R()
vars(r)["__pack" + "age__"] = "other"
from .util import WHO
