def f():
    locals()["__pack" + "age__"] = "other"
f()
from .util import WHO
