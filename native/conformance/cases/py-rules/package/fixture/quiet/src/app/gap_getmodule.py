import inspect
def f(): ...
setattr(inspect.getmodule(f), "__pack" + "age__", "other")
from .util import WHO
