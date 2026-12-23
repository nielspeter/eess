def f(): ...
vars(f)
f.__globals__["__pack" + "age__"] = "other"
from .util import WHO
