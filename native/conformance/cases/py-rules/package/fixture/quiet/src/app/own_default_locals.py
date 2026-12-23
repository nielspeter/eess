def f(names=locals()): names["__pack" + "age__"] = "other"
f()
from .util import WHO
